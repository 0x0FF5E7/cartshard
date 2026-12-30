//! Sound output. The sound library reads from its own thread, through a queue without a lock.
//!
//! The thread of the sound device must never wait: a lock held by the program for too long would be heard as a gap. The queue
//! has one writer and one reader, so two positions are enough.
//!
//! The clock of the sound card and the one of the PC are never exactly equal. Without a correction, the queue would slowly become
//! empty or full. [`Speaker::speed`] tells the resampler to give a little more or a little less.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};

use crate::chime::Chime;

/// Sound waiting to be played, one writer and one reader. A position never goes back, and wraps with the integer.
struct Queue {
    /// Left and right in one number, so a reader never gets half of a sample.
    samples: Vec<AtomicU64>,
    read: AtomicUsize,
    written: AtomicUsize,
}

impl Queue {
    /// `size` is a power of two.
    fn new(size: usize) -> Self {
        Self {
            samples: (0..size.next_power_of_two())
                .map(|_| AtomicU64::new(0))
                .collect(),
            read: AtomicUsize::new(0),
            written: AtomicUsize::new(0),
        }
    }

    fn len(&self) -> usize {
        self.written
            .load(Ordering::Acquire)
            .wrapping_sub(self.read.load(Ordering::Acquire))
    }

    /// What does not fit is dropped.
    fn push(&self, samples: &[[f32; 2]]) {
        let start = self.written.load(Ordering::Relaxed);
        let room = self.samples.len() - self.len();
        let samples = &samples[..samples.len().min(room)];
        for (i, [left, right]) in samples.iter().enumerate() {
            let both = u64::from(left.to_bits()) << 32 | u64::from(right.to_bits());
            let at = start.wrapping_add(i) % self.samples.len();
            self.samples[at].store(both, Ordering::Relaxed);
        }
        self.written
            .store(start.wrapping_add(samples.len()), Ordering::Release);
    }

    fn pop(&self) -> Option<[f32; 2]> {
        let at = self.read.load(Ordering::Relaxed);
        if at == self.written.load(Ordering::Acquire) {
            return None;
        }
        let both = self.samples[at % self.samples.len()].load(Ordering::Relaxed);
        self.read.store(at.wrapping_add(1), Ordering::Release);
        Some([(both >> 32) as u32, both as u32].map(f32::from_bits))
    }
}

/// Gives the sound to the device. A gap fades out instead of clicking.
struct Reader {
    queue: Arc<Queue>,
    /// The sounds of the menus. They never delay the game.
    menus: Arc<Queue>,
    last: [f32; 2],
}

impl Reader {
    fn new(queue: &Arc<Queue>, menus: &Arc<Queue>) -> Self {
        Self {
            queue: queue.clone(),
            menus: menus.clone(),
            last: [0.0; 2],
        }
    }

    fn next(&mut self) -> [f32; 2] {
        self.last = match self.queue.pop() {
            Some(sample) => sample,
            None => self.last.map(|value| value * 0.995),
        };
        let [left, right] = self.menus.pop().unwrap_or_default();
        [self.last[0] + left, self.last[1] + right]
    }
}

/// The sound device of the PC, open until this value is dropped.
pub struct Speaker {
    queue: Arc<Queue>,
    /// The sounds of the menus, which must not wait behind the sound of the game.
    menus: Arc<Queue>,
    lost: Arc<AtomicBool>,
    /// Samples in a second, as the device wants them.
    pub rate: u32,
    /// The device stops when this is dropped.
    _stream: Stream,
}

impl Speaker {
    /// Sound that waits in the queue, in milliseconds. With a buffer of 10 ms in the device, the total is near 30 ms.
    const WAITING: u32 = 20;

    /// The usual device of the PC.
    pub fn open() -> Result<Self, Box<dyn std::error::Error>> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("this PC has no sound output")?;
        let default = device.default_output_config()?;
        let format = default.sample_format();
        let config: StreamConfig = default.into();
        // A short buffer first. Not every device accepts one.
        let short = StreamConfig {
            buffer_size: BufferSize::Fixed(config.sample_rate / 100),
            ..config
        };
        let queue = Arc::new(Queue::new(config.sample_rate as usize / 4));
        let menus = Arc::new(Queue::new(config.sample_rate as usize / 4));
        let lost = Arc::new(AtomicBool::new(false));
        let open = |config| {
            let reader = Reader::new(&queue, &menus);
            start(&device, format, config, reader, &lost)
        };
        let stream = open(short).or_else(|_| open(config))?;
        Ok(Self {
            queue,
            menus,
            lost,
            rate: config.sample_rate,
            _stream: stream,
        })
    }

    /// Adds the sound of the game, left and right.
    pub fn push(&self, samples: &[[f32; 2]]) {
        self.queue.push(samples);
    }

    /// A sound of the menus, unless another one is still heard.
    pub fn chime(&self, chime: Chime, volume: f32) {
        if self.menus.len() == 0 {
            self.menus.push(&chime.samples(self.rate, volume));
        }
    }

    /// The device was removed or changed.
    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    /// Speed of the sound that keeps the queue at the right length, because the clock of the sound card and the one of
    /// the PC are never exactly equal.
    pub fn speed(&self) -> f64 {
        correction(
            self.queue.len(),
            (self.rate * Self::WAITING / 1000) as usize,
        )
    }
}

/// At most 0.5 %, which nobody hears.
fn correction(waiting: usize, wanted: usize) -> f64 {
    let error = (waiting as f64 - wanted as f64) / wanted as f64;
    1.0 + 0.005 * error.clamp(-1.0, 1.0)
}

fn start(
    device: &Device,
    format: SampleFormat,
    config: StreamConfig,
    reader: Reader,
    lost: &Arc<AtomicBool>,
) -> Result<Stream, cpal::Error> {
    let lost = lost.clone();
    let stream = match format {
        SampleFormat::I16 => build::<i16>(device, config, reader, lost),
        SampleFormat::U16 => build::<u16>(device, config, reader, lost),
        SampleFormat::I32 => build::<i32>(device, config, reader, lost),
        SampleFormat::U8 => build::<u8>(device, config, reader, lost),
        // The usual one. A device that refuses it gives an error.
        _ => build::<f32>(device, config, reader, lost),
    }?;
    stream.play()?;
    Ok(stream)
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: StreamConfig,
    mut reader: Reader,
    lost: Arc<AtomicBool>,
) -> Result<Stream, cpal::Error> {
    let channels = usize::from(config.channels);
    device.build_output_stream(
        config,
        move |out: &mut [T], _| {
            for frame in out.chunks_mut(channels) {
                write(&mut reader, frame);
            }
        },
        move |error| {
            use cpal::ErrorKind::{RealtimeDenied, Xrun};
            if !matches!(error.kind(), Xrun | RealtimeDenied) {
                lost.store(true, Ordering::Relaxed);
            }
        },
        None,
    )
}

/// One sample for every output of the device: both sides mixed on a single one, silence after the second one.
fn write<T: SizedSample + FromSample<f32>>(reader: &mut Reader, frame: &mut [T]) {
    let [left, right] = reader.next();
    match frame {
        [only] => *only = T::from_sample((left + right) / 2.0),
        [first, second, others @ ..] => {
            *first = T::from_sample(left);
            *second = T::from_sample(right);
            others.fill(T::EQUILIBRIUM);
        }
        [] => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_queue_gives_everything_in_order_between_two_threads() {
        let queue = Arc::new(Queue::new(256));
        let writer = {
            let queue = queue.clone();
            std::thread::spawn(move || {
                let mut next = 0;
                while next < 100_000 {
                    let room = 256 - queue.len();
                    let block: Vec<_> = (next..100_000.min(next + room.min(37)))
                        .map(|value| [value as f32, -(value as f32)])
                        .collect();
                    queue.push(&block);
                    next += block.len();
                    std::thread::yield_now();
                }
            })
        };
        let mut expected = 0;
        while expected < 100_000 {
            if let Some(sample) = queue.pop() {
                assert_eq!(sample, [expected as f32, -(expected as f32)]);
                expected += 1;
            }
        }
        writer.join().unwrap();
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn a_full_queue_drops_the_newest_sound() {
        let queue = Queue::new(8);
        queue.push(&[[1.0; 2]; 6]);
        queue.push(&[[2.0; 2]; 6]);
        let heard: Vec<f32> = std::iter::from_fn(|| queue.pop()).map(|s| s[0]).collect();
        assert_eq!(heard, [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0]);
    }

    #[test]
    fn a_gap_fades_out() {
        let queue = Arc::new(Queue::new(8));
        queue.push(&[[1.0, -1.0]]);
        let mut reader = Reader::new(&queue, &Arc::new(Queue::new(8)));
        assert_eq!(reader.next(), [1.0, -1.0]);
        let second = reader.next();
        assert!(second[0] < 1.0 && second[0] > 0.9 && second[1] == -second[0]);
        for _ in 0..3000 {
            reader.next();
        }
        assert!(reader.next()[0] < 0.001);
    }

    #[test]
    fn a_sound_of_the_menus_is_added_to_the_game() {
        let (queue, menus) = (Arc::new(Queue::new(8)), Arc::new(Queue::new(8)));
        queue.push(&[[0.5, 0.25]; 3]);
        menus.push(&[[0.125, 0.125]]);
        let mut reader = Reader::new(&queue, &menus);
        assert_eq!(reader.next(), [0.625, 0.375]);
        assert_eq!(reader.next(), [0.5, 0.25]);
        // The fade after the game does not hold the sound of the menus.
        reader.next();
        menus.push(&[[0.125, 0.125]]);
        assert!(reader.next()[0] > 0.6);
        assert!(reader.next()[0] < 0.5);
    }

    #[test]
    fn every_kind_of_output_gets_its_sample() {
        let queue = Arc::new(Queue::new(8));
        queue.push(&[[0.5, -0.25]; 3]);
        let mut reader = Reader::new(&queue, &Arc::new(Queue::new(8)));
        let mut stereo = [0i16; 2];
        write(&mut reader, &mut stereo);
        assert_eq!(stereo, [16_384, -8_192]);
        let mut mono = [0f32; 1];
        write(&mut reader, &mut mono);
        assert_eq!(mono, [0.125]);
        let mut six = [1u8; 6];
        write(&mut reader, &mut six);
        assert_eq!(six, [192, 96, 128, 128, 128, 128]);
    }

    #[test]
    fn the_speed_changes_by_half_a_percent_at_most() {
        assert_eq!(correction(960, 960), 1.0);
        assert_eq!(correction(0, 960), 0.995);
        assert_eq!(correction(100_000, 960), 1.005);
        assert!(correction(1000, 960) > 1.0);
    }
}
