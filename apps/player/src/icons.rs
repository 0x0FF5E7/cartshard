//! The icons of the menus: lines with round ends, drawn on a square of 24.

use cartshard_present::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Play,
    Back,
    Plus,
    Check,
    Search,
    Sliders,
    Exit,
    Disk,
    Undo,
    Restart,
    Sheet,
    Pencil,
    Star,
    Film,
    Camera,
    Export,
    Folder,
    File,
    Screen,
    Filters,
    Sound,
    Pad,
    Person,
    Info,
    Cartridge,
    Bolt,
    Home,
    Up,
}

enum Part {
    Line(&'static [(f32, f32)]),
    /// The last point joins the first one.
    Loop(&'static [(f32, f32)]),
    Circle(f32, f32, f32),
    Dot(f32, f32),
    /// Centre, radius, then the first and the last angle in degrees, clockwise from the right.
    Arc(f32, f32, f32, f32, f32),
}

use Part::{Arc, Circle, Dot, Line, Loop};

const STAR: &[(f32, f32)] = &[
    (12.0, 3.0),
    (14.7, 8.9),
    (21.0, 9.6),
    (16.3, 13.9),
    (17.6, 20.2),
    (12.0, 17.0),
    (6.4, 20.2),
    (7.7, 13.9),
    (3.0, 9.6),
    (9.3, 8.9),
];

impl Icon {
    fn parts(self) -> &'static [Part] {
        match self {
            Self::Play => &[Loop(&[(7.0, 4.0), (19.0, 12.0), (7.0, 20.0)])],
            Self::Back => &[Line(&[(14.5, 5.0), (7.5, 12.0), (14.5, 19.0)])],
            Self::Plus => &[
                Line(&[(12.0, 5.0), (12.0, 19.0)]),
                Line(&[(5.0, 12.0), (19.0, 12.0)]),
            ],
            Self::Check => &[Line(&[(5.0, 12.5), (10.0, 17.5), (19.0, 7.0)])],
            Self::Search => &[Circle(10.5, 10.5, 6.0), Line(&[(15.0, 15.0), (20.0, 20.0)])],
            Self::Sliders => &[
                Line(&[(4.0, 7.0), (12.5, 7.0)]),
                Line(&[(18.0, 7.0), (20.0, 7.0)]),
                Circle(15.2, 7.0, 2.6),
                Line(&[(4.0, 17.0), (6.0, 17.0)]),
                Line(&[(11.5, 17.0), (20.0, 17.0)]),
                Circle(8.8, 17.0, 2.6),
            ],
            Self::Exit => &[
                Line(&[(10.0, 4.0), (4.0, 4.0), (4.0, 20.0), (10.0, 20.0)]),
                Line(&[(9.5, 12.0), (20.0, 12.0)]),
                Line(&[(15.5, 7.5), (20.0, 12.0), (15.5, 16.5)]),
            ],
            Self::Disk => &[
                Loop(&[
                    (4.0, 4.0),
                    (16.5, 4.0),
                    (20.0, 7.5),
                    (20.0, 20.0),
                    (4.0, 20.0),
                ]),
                Line(&[(8.0, 20.0), (8.0, 14.0), (16.0, 14.0), (16.0, 20.0)]),
                Line(&[(8.0, 4.0), (8.0, 8.5), (14.0, 8.5)]),
            ],
            Self::Undo => &[
                Line(&[(8.0, 4.5), (4.0, 8.5), (8.0, 12.5)]),
                Line(&[(4.0, 8.5), (14.5, 8.5)]),
                Arc(14.5, 14.0, 5.5, -90.0, 90.0),
                Line(&[(14.5, 19.5), (9.0, 19.5)]),
            ],
            Self::Restart => &[
                Arc(12.0, 12.0, 7.5, -20.0, 280.0),
                Line(&[(8.7, 2.6), (13.3, 4.6), (10.3, 8.6)]),
            ],
            Self::Sheet => &[
                Loop(&[(5.0, 3.5), (19.0, 3.5), (19.0, 20.5), (5.0, 20.5)]),
                Line(&[(9.0, 8.5), (15.0, 8.5)]),
                Line(&[(9.0, 12.5), (15.0, 12.5)]),
                Line(&[(9.0, 16.5), (12.0, 16.5)]),
            ],
            Self::Pencil => &[
                Loop(&[
                    (4.0, 20.0),
                    (5.0, 15.0),
                    (15.5, 4.5),
                    (19.5, 8.5),
                    (9.0, 19.0),
                ]),
                Line(&[(12.8, 7.2), (16.8, 11.2)]),
            ],
            Self::Star => &[Loop(STAR)],
            Self::Film => &[
                Loop(&[(3.0, 5.0), (21.0, 5.0), (21.0, 19.0), (3.0, 19.0)]),
                Line(&[(8.0, 5.0), (8.0, 19.0)]),
                Line(&[(16.0, 5.0), (16.0, 19.0)]),
                Line(&[(3.0, 12.0), (8.0, 12.0)]),
                Line(&[(16.0, 12.0), (21.0, 12.0)]),
            ],
            Self::Camera => &[
                Loop(&[
                    (3.0, 7.0),
                    (8.0, 7.0),
                    (9.5, 4.5),
                    (14.5, 4.5),
                    (16.0, 7.0),
                    (21.0, 7.0),
                    (21.0, 19.0),
                    (3.0, 19.0),
                ]),
                Circle(12.0, 13.0, 3.4),
            ],
            Self::Export => &[
                Line(&[(12.0, 15.0), (12.0, 4.0)]),
                Line(&[(7.5, 8.5), (12.0, 4.0), (16.5, 8.5)]),
                Line(&[(4.0, 14.0), (4.0, 20.0), (20.0, 20.0), (20.0, 14.0)]),
            ],
            Self::Folder => &[Loop(&[
                (3.0, 5.0),
                (9.0, 5.0),
                (11.5, 8.0),
                (21.0, 8.0),
                (21.0, 19.0),
                (3.0, 19.0),
            ])],
            Self::File => &[
                Loop(&[
                    (6.0, 3.5),
                    (13.5, 3.5),
                    (18.5, 8.5),
                    (18.5, 20.5),
                    (6.0, 20.5),
                ]),
                Line(&[(13.0, 4.0), (13.0, 9.0), (18.0, 9.0)]),
            ],
            Self::Screen => &[
                Loop(&[(3.0, 5.0), (21.0, 5.0), (21.0, 16.5), (3.0, 16.5)]),
                Line(&[(8.5, 20.5), (15.5, 20.5)]),
            ],
            Self::Filters => &[
                Circle(12.0, 8.5, 5.0),
                Circle(8.3, 15.0, 5.0),
                Circle(15.7, 15.0, 5.0),
            ],
            Self::Sound => &[
                Loop(&[
                    (4.0, 9.5),
                    (7.5, 9.5),
                    (12.0, 5.0),
                    (12.0, 19.0),
                    (7.5, 14.5),
                    (4.0, 14.5),
                ]),
                Arc(12.5, 12.0, 4.0, -45.0, 45.0),
                Arc(12.5, 12.0, 8.0, -45.0, 45.0),
            ],
            Self::Pad => &[
                Arc(7.0, 12.0, 5.0, 90.0, 270.0),
                Arc(17.0, 12.0, 5.0, -90.0, 90.0),
                Line(&[(7.0, 7.0), (17.0, 7.0)]),
                Line(&[(7.0, 17.0), (17.0, 17.0)]),
                Line(&[(7.5, 10.0), (7.5, 14.0)]),
                Line(&[(5.5, 12.0), (9.5, 12.0)]),
                Dot(15.0, 13.5),
                Dot(18.0, 10.5),
            ],
            Self::Person => &[
                Circle(12.0, 5.0, 2.2),
                Line(&[(5.0, 9.5), (19.0, 9.5)]),
                Line(&[(12.0, 9.5), (12.0, 14.0)]),
                Line(&[(8.0, 21.0), (12.0, 14.0), (16.0, 21.0)]),
            ],
            Self::Info => &[
                Circle(12.0, 12.0, 8.8),
                Line(&[(12.0, 11.5), (12.0, 16.5)]),
                Dot(12.0, 7.6),
            ],
            Self::Cartridge => &[
                Loop(&[
                    (5.0, 3.5),
                    (19.0, 3.5),
                    (19.0, 17.0),
                    (16.0, 17.0),
                    (16.0, 20.5),
                    (8.0, 20.5),
                    (8.0, 17.0),
                    (5.0, 17.0),
                ]),
                Line(&[(9.0, 8.0), (15.0, 8.0)]),
                Line(&[(9.0, 12.0), (15.0, 12.0)]),
            ],
            Self::Bolt => &[Loop(&[
                (13.5, 3.0),
                (6.0, 13.5),
                (11.0, 13.5),
                (10.0, 21.0),
                (18.0, 10.0),
                (12.5, 10.0),
            ])],
            Self::Home => &[
                Line(&[(3.0, 12.0), (12.0, 4.0), (21.0, 12.0)]),
                Line(&[(6.0, 10.5), (6.0, 20.0), (18.0, 20.0), (18.0, 10.5)]),
            ],
            Self::Up => &[
                Line(&[(12.0, 20.0), (12.0, 5.0)]),
                Line(&[(6.0, 11.0), (12.0, 5.0), (18.0, 11.0)]),
            ],
        }
    }

    pub fn paint(self, painter: &Painter, area: Rect, colour: Color32) {
        let scale = area.width() / 24.0;
        let stroke = Stroke::new(2.6 * scale, colour);
        let place = |(x, y): (f32, f32)| area.min + [x * scale, y * scale].into();
        // `egui` cuts the ends of a line: a disc on each point makes them round.
        let round = |points: Vec<Pos2>, closed: bool| {
            for &point in &points {
                painter.circle_filled(point, stroke.width / 2.0, colour);
            }
            painter.add(if closed {
                Shape::closed_line(points, stroke)
            } else {
                Shape::line(points, stroke)
            });
        };
        for part in self.parts() {
            match *part {
                Line(points) => round(points.iter().copied().map(place).collect(), false),
                Loop(points) => round(points.iter().copied().map(place).collect(), true),
                Circle(x, y, radius) => {
                    painter.circle_stroke(place((x, y)), radius * scale, stroke);
                }
                Dot(x, y) => {
                    painter.circle_filled(place((x, y)), 1.7 * scale, colour);
                }
                Arc(x, y, radius, first, last) => {
                    let step = |step: u8| {
                        let angle = first + (last - first) * f32::from(step) / 16.0;
                        let (sin, cos) = angle.to_radians().sin_cos();
                        place((x + radius * cos, y + radius * sin))
                    };
                    round((0..=16).map(step).collect(), false);
                }
            }
        }
    }

    /// The star of a favourite is full.
    pub fn paint_full(self, painter: &Painter, area: Rect, colour: Color32) {
        if self == Self::Star {
            let scale = area.width() / 24.0;
            let place = |&(x, y): &(f32, f32)| area.min + [x * scale, y * scale].into();
            let points: Vec<_> = STAR.iter().map(place).collect();
            // A star is not convex: one triangle for each half of a branch.
            for (at, &point) in points.iter().enumerate() {
                let next = points[(at + 1) % points.len()];
                let triangle = vec![place(&(12.0, 12.3)), point, next];
                painter.add(Shape::convex_polygon(triangle, colour, Stroke::NONE));
            }
        }
        self.paint(painter, area, colour);
    }
}
