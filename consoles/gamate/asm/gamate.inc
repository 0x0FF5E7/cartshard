; Names for the Gamate hardware, from the wiki page Gamate-Memory-Map.

BUTTONS         = $4400         ; a pressed button reads 0
BUTTON_A        = $10
BUTTON_START    = $40

LINK_IN         = $4800

SCREEN_MODE     = $5001
MODE_STEP_ROW   = $40           ; move down after each access, instead of right
MODE_WINDOW     = $20           ; rows D0-DF stay at the top of the screen
MODE_BLANK      = $80
SCROLL_X        = $5002
SCROLL_Y        = $5003
VIDEO_COLUMN    = $5004         ; bit 7 selects the bitplane
PLANE_1         = $80
VIDEO_ROW       = $5005
VIDEO_READ      = $5006
VIDEO_WRITE     = $5007

; RAM used by the BIOS
LINK_BYTE       = $0A
IRQ_COUNT       = $0B
IRQ_ENABLE      = $0C           ; 0 disables the interrupt routines of the cartridge
IRQ_TOTAL       = $0E           ; four bytes, highest first
LINK_FLAG       = $E8           ; FF after a byte is received

; Header of a cartridge. `cartshard header` fills the first 32 bytes.
.macro cartridge_header start, nmi, irq
        .segment "HEADER"
        .res 32, 0
        jmp start
        jmp nmi
        jmp irq
.endmacro
