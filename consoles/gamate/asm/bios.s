; Open BIOS for the Gamate.
;
; Written only from the interface described on the wiki page Gamate-BIOS-and-Boot: addresses, inputs and results. The code of
; the original BIOS was never read. Whoever has read a disassembly of it must not change this file.
; Some games are paced by the time a routine takes. The comments "Pace" mark waits that give the documented durations.

        .include "gamate.inc"

CART_START      = $6020
CART_NMI        = $6023
CART_IRQ        = $6026
FONT            = $6029         ; 8 bytes per character
FONT_CAPITALS   = $6081
FONT_SMALL      = $6151

SOURCE          = $00           ; data of plane 0, or the only data
SOURCE_2        = $02           ; data of plane 1, or the tile that is drawn
TILES_0         = $06           ; tiles of plane 0
TILES_1         = $08           ; tiles of plane 1
RANDOM          = $12
MODE_EXTRA      = $15           ; bits that the cartridge adds to the screen mode, such as MODE_WINDOW
COLUMN          = $18           ; bit 7 selects the plane, as in VIDEO_COLUMN
ROW             = $19
PATTERN         = $1A
BLOCK           = $1B           ; tiles / 32
WIDTH           = $1C
HEIGHT          = $1D
COUNT           = $1E
SPRITES         = $21           ; 16 records: X, Y, tile, two unused bytes, then X, Y and tile of the previous picture
SPRITES_END     = 128
SMALL_SPRITES   = 64            ; the first eight sprites have 16 x 16 pixels, the others 8 x 8
NUMBER          = $A1           ; length, then six characters
FILL_PLANE      = $A8

; The work RAM of the sprites
sprite          = $0300         ; position in the table
cell_size       = $0301         ; columns and rows of tiles
cell_x          = $0302
cells_left      = $0303
rows_left       = $0304
shift           = $0305
lines           = $0306         ; pixel rows of the sprite
place           = $0307
shape_0         = $0308         ; plane 0 of the sprite: three columns of 16 rows
shape_1         = $0338         ; plane 1
behind          = $0368         ; one column of the picture under it

WORK_ROW        = $E6           ; the work area: 25 rows of tile numbers in plane 0

.macro set_mode bits
        lda #bits
        ora MODE_EXTRA
        sta SCREEN_MODE
.endmacro

; Pace: lasts 5 x count + 3 cycles. Changes A.
.macro pace count
        lda #count
        sec
        sbc #1
        bne *-2                 ; to the previous instruction
.endmacro

; Advances in the data of a map. Y is the low part of the position.
.macro next
        iny
        bne *+4                 ; over the next instruction
        inc SOURCE + 1
.endmacro

        .segment "TABLE"

        jmp logo
        jmp wait_8
        jmp wait_5
        jmp wait_24
        jmp clear_screen
        jmp clear_work_area
        jmp draw_text
        jmp draw_image
        jmp draw_pairs
        jmp store_pairs
        jmp draw_plain
        jmp store_plain
        jmp clear_sprites
        jmp draw_sprites
        jmp fill_plane_0
        jmp fill_plane_1
        jmp random
        jmp number
        jmp show_checksum

        .code

; Start -----------------------------------------------------------------------------------------------------------------

reset:
        sei
        cld
        ldx #$FF
        txs
        inx
        txa
@clear:
        sta $0000,x
        sta $0100,x
        sta $0200,x
        sta $0300,x
        inx
        bne @clear
        sta SCROLL_X
        sta SCROLL_Y
        lda #$FF
        sta RANDOM
        sta RANDOM + 1
        sta LINK_BYTE
        jsr clear_screen
        jsr clear_work_area
        cli

; The name of the project, for about one second. Any button shortens it.
        ldx #0
@letter:
        lda name_places,x
        sta VIDEO_COLUMN
        sta COLUMN
        lda #68
        sta VIDEO_ROW
        ldy name_letters,x
        lda #8
        sta COUNT
@row:
        lda letters,y
        sta VIDEO_WRITE
        iny
        dec COUNT
        bne @row
        inx
        cpx #9
        bne @letter
@wait:
        lda BUTTONS
        eor #$FF
        bne @start
        lda IRQ_COUNT
        bpl @wait
@start:
        jsr clear_screen
        lda #0
        sta IRQ_COUNT
        lda #1
        sta IRQ_ENABLE
        jmp CART_START

name_places:                    ; plane 1
        .byte $85, $86, $87, $88, $89, $8A, $8B, $8C, $8D
name_letters:                   ; CARTSHARD
        .byte 0, 8, 16, 24, 32, 40, 8, 16, 48
letters:
        .byte %00111100, %01100110, %01100000, %01100000, %01100000, %01100110, %00111100, 0
        .byte %00011000, %00111100, %01100110, %01100110, %01111110, %01100110, %01100110, 0
        .byte %01111100, %01100110, %01100110, %01111100, %01101100, %01100110, %01100110, 0
        .byte %01111110, %00011000, %00011000, %00011000, %00011000, %00011000, %00011000, 0
        .byte %00111100, %01100110, %01100000, %00111100, %00000110, %01100110, %00111100, 0
        .byte %01100110, %01100110, %01100110, %01111110, %01100110, %01100110, %01100110, 0
        .byte %01111000, %01101100, %01100110, %01100110, %01100110, %01101100, %01111000, 0

; Interrupts --------------------------------------------------------------------------------------------------------------

irq:
        pha
        tya
        pha
        inc IRQ_COUNT
        inc IRQ_TOTAL + 3
        bne @counted
        inc IRQ_TOTAL + 2
        bne @counted
        inc IRQ_TOTAL + 1
        bne @counted
        inc IRQ_TOTAL
@counted:
        lda IRQ_ENABLE
        beq @done
        jsr CART_IRQ
@done:
        pla
        tay
        pla
        rti

nmi:
        pha
        lda LINK_IN
        sta LINK_BYTE
        lda #$FF
        sta LINK_FLAG
        lda IRQ_ENABLE
        beq @done
        jsr CART_NMI
@done:
        pla
        rti

; Waits: until the interrupt counter is high enough, then clear it. X and Y stay.

.macro wait_for ticks
        .local again
again:
        lda IRQ_COUNT
        cmp #ticks
        bcc again
        lda #0
        sta IRQ_COUNT
        rts
.endmacro

wait_8:
        wait_for 8
wait_5:
        wait_for 5
wait_24:
        wait_for 24

; Clearing and filling ----------------------------------------------------------------------------------------------------

; Rows 00-C7 of both planes. The screen is blank in the meantime.
clear_screen:
        set_mode MODE_BLANK
        lda #0
        jsr @plane
        lda #PLANE_1
        jsr @plane
        sta COUNT
        set_mode MODE_STEP_ROW
        rts
@plane:
        sta COUNT
        sta VIDEO_COLUMN
        lda #0
        sta VIDEO_ROW
        ldy #200
@row:
        pha                     ; Pace
        pla
        nop
        nop
        nop
        nop
        ldx #32
@byte:
        sta VIDEO_WRITE
        dex
        bne @byte
        dey
        bne @row
        lda COUNT
        rts

clear_work_area:
        ldx #$FF
        stx WIDTH
        inx
        ldy #25
        sty HEIGHT
        ldy #WORK_ROW
        txa
        ; continues

; A: pattern, X and Y: position, WIDTH and HEIGHT. Horizontal positions and widths lose their three lowest bits.
fill_plane_0:
        sta PATTERN
        lda #0
        beq fill
fill_plane_1:
        sta PATTERN
        lda #PLANE_1
fill:
        pha                     ; Pace
        pla
        sta FILL_PLANE
        txa
        lsr
        lsr
        lsr
        ora FILL_PLANE
        sta COLUMN
        sty ROW
        set_mode MODE_STEP_ROW
        lda WIDTH
        lsr
        lsr
        lsr
        tax
@column:
        lda COLUMN
        sta VIDEO_COLUMN
        lda ROW
        sta VIDEO_ROW
        lda PATTERN
        ldy HEIGHT
@row:
        sta VIDEO_WRITE
        dey
        bne @row
        inc COLUMN
        dex
        bne @column
        rts

.macro glyph base
        .repeat 8, i
        lda base + i,x
        sta VIDEO_WRITE
        .endrepeat
.endmacro

; Text and images ---------------------------------------------------------------------------------------------------------

; SOURCE: number of characters, then the text. X and Y: position. Drawn in plane 1.
draw_text:
        txa
        lsr
        lsr
        lsr
        ora #PLANE_1
        sta COLUMN
        sty ROW
        set_mode MODE_STEP_ROW
        ldy #0
@character:
        iny
        lda COLUMN
        sta VIDEO_COLUMN
        lda ROW
        sta VIDEO_ROW
        lda (SOURCE),y
        cmp #'A' + 32
        bcs @small
        cmp #'A'
        bcs @capital
        cmp #' ' + 1
        bcs @sign
        lda #'0' - 1            ; the first character of the font is empty
@sign:
        sec
        sbc #'0' - 1
        asl
        asl
        asl
        tax
        glyph FONT
        jmp @next
@capital:
        sbc #'A'
        asl
        asl
        asl
        tax
        glyph FONT_CAPITALS
        jmp @next
@small:
        sbc #'A' + 32
        asl
        asl
        asl
        tax
        glyph FONT_SMALL
@next:
        stx PATTERN
        lda #0
        sta BLOCK
        pace 16
        inc COLUMN
        tya
        ldy #0
        cmp (SOURCE),y
        beq @done
        tay
        jmp @character
@done:
        tay
        rts

; SOURCE and SOURCE_2: bytes of plane 0 and of plane 1, column by column. X and Y: position. WIDTH and HEIGHT in pixels.
draw_image:
        txa
        pha
        lsr
        lsr
        lsr
        sta COLUMN
        sty ROW
        set_mode MODE_STEP_ROW
        lda WIDTH
        lsr
        lsr
        lsr
        sta WIDTH
        jsr @plane
        lda SOURCE_2
        sta SOURCE
        lda SOURCE_2 + 1
        sta SOURCE + 1
        lda COLUMN
        sec
        sbc WIDTH
        ora #PLANE_1
        sta COLUMN
        jsr @plane
        pla
        tax
        rts
@plane:
        ldy #0
        lda WIDTH
        sta COUNT
@column:
        lda COLUMN
        sta VIDEO_COLUMN
        lda ROW
        sta VIDEO_ROW
        nop                     ; Pace
        nop
        ldx HEIGHT
@row:
        lda (SOURCE),y
        sta VIDEO_WRITE
        nop                     ; Pace
        iny
        dex
        bne @row
        inc COLUMN
        dec COUNT
        bne @column
        rts

; Tile maps ---------------------------------------------------------------------------------------------------------------

; SOURCE: for each row, its number, its tiles, then FF. FE instead of a row number ends the map. Tile 0 is not drawn.
draw_plain:
        set_mode MODE_STEP_ROW
        pace 8
        ldy #0
@row:
        lda (SOURCE),y
        cmp #$FE
        beq @done
        next
        sta ROW
        pace 18
        lda #0
        sta COLUMN
@tile:
        lda (SOURCE),y
        next
        cmp #$FF
        beq @row
        tax
        jsr wait_for_tile
        pace 3
        txa
        beq @drawn
        pace 4
        jsr draw_tile
@drawn:
        inc COLUMN
        bne @tile
@done:
        rts

; The same, but each tile is followed by the number of times it is repeated.
draw_pairs:
        set_mode MODE_STEP_ROW
        pace 8
        ldy #0
@row:
        lda (SOURCE),y
        cmp #$FE
        beq @done
        next
        sta ROW
        pace 18
        lda #0
        sta COLUMN
@pair:
        lda (SOURCE),y
        next
        cmp #$FF
        beq @row
        tax
        jsr wait_for_tile
        pace 11
        lda (SOURCE),y
        next
        cpx #0
        beq @skip
@repeat:
        pha
        jsr draw_tile
        inc COLUMN
        pla
        sec
        sbc #1
        bne @repeat
        beq @pair
@skip:
        clc
        adc COLUMN
        sta COLUMN
        jmp @pair
@done:
        rts

; Pace: 150 cycles, and 32 more for each 32 tiles. X: tile. X and Y stay.
wait_for_tile:
        tya
        pha
        txa
        lsr
        lsr
        lsr
        lsr
        lsr
        tay
        beq @base
@block:
        pace 4
        nop
        nop
        dey
        bne @block
@base:
        pace 21
        pla
        tay
        rts

; X: tile. Drawn in both planes at COLUMN and ROW, in tiles. X and Y stay.
.macro tile_plane tiles
        lda tiles
        sta SOURCE_2
        lda BLOCK
        clc
        adc tiles + 1
        sta SOURCE_2 + 1
        lda ROW
        asl
        asl
        asl
        sta VIDEO_ROW
        ldy PATTERN
        .repeat 8, i
        lda (SOURCE_2),y
        sta VIDEO_WRITE
        .if i < 7
        iny
        .endif
        .endrepeat
.endmacro

draw_tile:
        tya
        pha
        txa
        asl
        asl
        asl
        sta PATTERN
        txa
        lsr
        lsr
        lsr
        lsr
        lsr
        sta BLOCK
        lda COLUMN
        sta VIDEO_COLUMN
        tile_plane TILES_0
        lda COLUMN
        ora #PLANE_1
        sta VIDEO_COLUMN
        tile_plane TILES_1
        pla
        tay
        rts

; The same maps, but the tile numbers go to the work area.
store_plain:
        jsr empty_work_area
@row:
        jsr work_row
        beq @done
@tile:
        .repeat 6               ; Pace
        nop
        .endrepeat
        lda (SOURCE),y
        next
        cmp #$FF
        beq @row
        sta VIDEO_WRITE
        bne @tile
@done:
        rts

store_pairs:
        jsr empty_work_area
@row:
        jsr work_row
        beq @done
@pair:
        lda (SOURCE),y
        next
        cmp #$FF
        beq @row
        pha
        lda (SOURCE),y
        next
        sta PATTERN
        pace 3
        ldx PATTERN
        pla
@repeat:
        sta VIDEO_WRITE
        dex
        bne @repeat
        beq @pair
@done:
        rts

; Clears all 32 columns of the work area. The write address then moves right after each byte.
empty_work_area:
        set_mode 0
        lda #0
        sta VIDEO_COLUMN
        ldy #WORK_ROW
        sty VIDEO_ROW
        ldy #25
@row:
        ldx #32
@byte:
        sta VIDEO_WRITE
        dex
        bne @byte
        .repeat 5               ; Pace
        nop
        .endrepeat
        dey
        bne @row
        rts

; Reads a row number and goes to the start of this row. The zero flag is set at the end of the map.
work_row:
        lda (SOURCE),y
        cmp #$FE
        beq @done
        next
        .repeat 5               ; Pace
        nop
        .endrepeat
        clc
        adc #WORK_ROW
        sta VIDEO_ROW
        lda #0
        sta VIDEO_COLUMN
        lda #1
@done:
        rts

; Sprites -----------------------------------------------------------------------------------------------------------------

clear_sprites:
        ldx #SPRITES_END - 8
        lda #$FF
@sprite:
        nop                     ; Pace
        nop
        sta SPRITES + 2,x
        sta SPRITES + 7,x
        txa
        sec
        sbc #8
        tax
        lda #$FF
        bcs @sprite
        rts

; Puts back what was under the sprites of the previous picture, then draws the new ones, the last one on top.
; A, X and Y stay.
draw_sprites:
        pha
        txa
        pha
        tya
        pha
        set_mode MODE_STEP_ROW
        ldx #0
@old:
        pace 15
        lda SPRITES + 7,x
        cmp #$FF
        beq @no_old
        jsr erase_sprite
@no_old:
        txa
        clc
        adc #8
        tax
        bpl @old
        ldx #0
@new:
        pace 15
        lda SPRITES + 2,x
        cmp #$FF
        beq @no_new
        jsr draw_sprite
@no_new:
        txa
        clc
        adc #8
        tax
        bpl @new
        pla
        tay
        pla
        tax
        pla
        rts

; X: position in the table, which stays. Draws the background again, from the tile numbers of the work area.
erase_sprite:
        stx sprite
        lda SPRITES + 5,x
        lsr
        lsr
        lsr
        sta cell_x
        lda SPRITES + 6,x
        lsr
        lsr
        lsr
        sta ROW
        lda #2
        cpx #SMALL_SPRITES
        bcs @size
        lda #3
@size:
        sta cell_size
        sta rows_left
@row:
        lda cell_x
        sta COLUMN
        lda cell_size
        sta cells_left
@cell:
        lda COLUMN
        sta VIDEO_COLUMN
        lda ROW
        clc
        adc #WORK_ROW
        sta VIDEO_ROW
        ldx VIDEO_READ
        jsr wait_for_tile
        jsr draw_tile
        inc COLUMN
        dec cells_left
        bne @cell
        inc ROW
        dec rows_left
        bne @row
        ldx sprite
        rts

draw_sprite:
        stx sprite
        lda SPRITES,x
        and #7
        sta shift
        lda SPRITES,x
        lsr
        lsr
        lsr
        sta COLUMN
        lda SPRITES + 1,x
        sta ROW
        jsr empty_shapes

        ; The shape, against the left side
        lda SPRITES + 2,x
        ldy #0
        jsr copy_tile
        lda sprite
        cmp #SMALL_SPRITES
        bcc @large
        pace 100
        lda #8
        sta lines
        lda #2                  ; columns touched, with the one for the shifted pixels
        sta cells_left

        ; Moved right by 0 to 7 pixels
        ldy shift
        beq @shifted
@small_pixel:
        ldx #8
@small_line:
        lsr shape_0 - 1,x
        ror shape_0 + 15,x
        lsr shape_1 - 1,x
        ror shape_1 + 15,x
        dex
        bne @small_line
        dey
        bne @small_pixel
        beq @shifted
@large:
        ldx sprite
        lda SPRITES + 2,x
        clc
        adc #1
        ldy #16
        jsr copy_tile
        ldx sprite
        lda SPRITES + 2,x
        clc
        adc #2
        ldy #8
        jsr copy_tile
        ldx sprite
        lda SPRITES + 2,x
        clc
        adc #3
        ldy #24
        jsr copy_tile
        ldx #3
@pace:
        pace 230
        dex
        bne @pace
        lda #16
        sta lines
        lda #3
        sta cells_left
        ldy shift
        beq @shifted
@large_pixel:
        ldx #16
@large_line:
        lsr shape_0 - 1,x
        ror shape_0 + 15,x
        ror shape_0 + 31,x
        lsr shape_1 - 1,x
        ror shape_1 + 15,x
        ror shape_1 + 31,x
        dex
        bne @large_line
        dey
        bne @large_pixel
@shifted:

        ; Joined to the picture. A pixel of colour 0 lets the picture through.
        ldx #0
@column:
        stx place
        ldy #0
        jsr go_to_plane
@read_0:
        lda VIDEO_READ
        sta behind,y
        iny
        cpy lines
        bne @read_0
        ldy #0
        jsr go_to_plane
@write_0:
        lda shape_0,x
        ora shape_1,x
        eor #$FF
        and behind,y
        ora shape_0,x
        sta VIDEO_WRITE
        inx
        iny
        cpy lines
        bne @write_0
        lda COLUMN
        eor #PLANE_1
        sta COLUMN
        ; Plane 1: the same with the shapes exchanged
        ldx place
        ldy #0
        jsr go_to_plane
@read_1:
        lda VIDEO_READ
        sta behind,y
        iny
        cpy lines
        bne @read_1
        ldy #0
        jsr go_to_plane
@write_1:
        lda shape_0,x
        ora shape_1,x
        eor #$FF
        and behind,y
        ora shape_1,x
        sta VIDEO_WRITE
        inx
        iny
        cpy lines
        bne @write_1
        lda COLUMN
        eor #PLANE_1
        sta COLUMN
        inc COLUMN
        lda place
        clc
        adc #16
        tax
        dec cells_left
        beq @drawn
        jmp @column
@drawn:
        ldx sprite
        rts

go_to_plane:
        lda COLUMN
        sta VIDEO_COLUMN
        lda ROW
        sta VIDEO_ROW
        rts

; X stays.
empty_shapes:
        ldy #47
        lda #0
@byte:
        sta shape_0,y
        sta shape_1,y
        dey
        bpl @byte
        rts

; A: tile. Y: place in the shapes.
copy_tile:
        sty place
        tax
        jsr wait_for_tile
        txa
        asl
        asl
        asl
        sta PATTERN
        lda TILES_0
        sta SOURCE_2
        lda TILES_1
        sta SOURCE
        txa
        lsr
        lsr
        lsr
        lsr
        lsr
        pha
        clc
        adc TILES_0 + 1
        sta SOURCE_2 + 1
        pla
        clc
        adc TILES_1 + 1
        sta SOURCE + 1
        ldx place
        ldy PATTERN
        lda #8
        sta COUNT
@row:
        lda (SOURCE_2),y
        sta shape_0,x
        lda (SOURCE),y
        sta shape_1,x
        inx
        iny
        dec COUNT
        bne @row
        rts

; Numbers -----------------------------------------------------------------------------------------------------------------

; The new bit is bit 4 with bit 10 of the state. Zero would never change: it is replaced.
random:
        pace 8
        lda RANDOM
        ora RANDOM + 1
        bne @alive
        lda #$FF
        sta RANDOM
        sta RANDOM + 1
@alive:
        lda RANDOM + 1
        asl
        asl
        eor RANDOM
        and #$10
        cmp #$10
        rol RANDOM
        rol RANDOM + 1
        lda RANDOM
        rts

.macro two_digits at
        pha
        lsr
        lsr
        lsr
        lsr
        ora #'0'
        sta at
        pla
        and #$0F
        ora #'0'
        sta at + 1
.endmacro

; A, X and Y: two digits each, highest first. FF in Y gives two spaces. X stays.
number:
        two_digits NUMBER + 1
        txa
        two_digits NUMBER + 3
        cpy #$FF
        beq @no_digits
        tya
        two_digits NUMBER + 5
        jmp @length
@no_digits:
        lda #' '
        sta NUMBER + 5
        sta NUMBER + 6
@length:
        lda #6
        sta NUMBER
        ldy #0
@zero:
        lda NUMBER + 1,y
        cmp #'0'
        bne @done
        lda #' '
        sta NUMBER + 1,y
        iny
        cpy #5
        bne @zero
@done:
        lda #6
        rts

; The original draws the logo of its maker here. This BIOS shows none.
logo:
        set_mode MODE_STEP_ROW
        pace 161
        pace 161
; No known game calls this routine, and what it draws is not documented.
show_checksum:
        rts

        .segment "VECTORS"
        .addr nmi, reset, irq
