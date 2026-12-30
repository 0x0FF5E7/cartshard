; Lantern Run: a small original game for the Gamate.
;
; Run through the night, jump over the obstacles. Start begins a run, A jumps.
; It uses no BIOS routine, only the interrupt counter that the header asks for.
;
; The console has no sprites and no way to know where the screen refresh is, so an object that is erased and drawn again
; would flicker. Here the character is alone in plane 1 and everything else above the ground is in plane 0. The new
; picture of the character replaces the old one directly, then only the uncovered edges are cleared.

        .include "gamate.inc"

MODE            = MODE_STEP_ROW | MODE_WINDOW
TICKS           = 3             ; timer interrupts per step: 45 steps per second
PLAYER_X        = 24
FLOOR           = 120           ; first row of the ground
OBJECT_ROWS     = 24            ; height of the character and of the obstacles
OBJECT_TOP      = FLOOR - OBJECT_ROWS
JUMP_STEPS      = 32
SLOTS           = 3             ; obstacles that can exist together
MESSAGE_ROW     = $D4           ; inside the fixed window
MESSAGE_SIZE    = 11
SCORE_COLUMN    = 15
FASTEST         = 4

        .zeropage
ticks:          .res 1
seed:           .res 1
held:           .res 1          ; buttons seen at the last step
pressed:        .res 1          ; buttons that have just been pressed
scroll:         .res 1
speed:          .res 1          ; pixels per step
steps:          .res 1
jump:           .res 1          ; 0 on the ground, else the position in the jump
height:         .res 1
column:         .res 1          ; first column and row of the character in video memory
row:            .res 1
old_column:     .res 1
old_row:        .res 1
gap:            .res 1          ; pixels before the next obstacle
hit:            .res 1
digits:         .res 4          ; score, highest digit first
pointer:        .res 2
text_column:    .res 1
text_row:       .res 1
count:          .res 1
temp:           .res 1
slot:           .res 1
kinds:          .res SLOTS      ; 0 free, 1 rock, 2 post
columns:        .res SLOTS

        cartridge_header start, nmi, irq

        .code

irq:
        inc ticks
nmi:
        rts

start:
        lda #0
        sta IRQ_ENABLE
        ldx #columns + SLOTS - ticks - 1
@clear:
        sta ticks,x
        dex
        bpl @clear
        lda #MODE | MODE_BLANK
        sta SCREEN_MODE
        lda #0
        sta SCROLL_X
        sta SCROLL_Y
        jsr clear_video
        jsr draw_scene
        lda #1
        sta IRQ_ENABLE
        cli

; Title screen
        lda #<title_text
        ldx #>title_text
        ldy #56
        jsr print_title
        lda #<start_text
        ldx #>start_text
        jsr print_message
        jsr place_player
        lda column
        sta old_column
        lda row
        sta old_row
        jsr draw_player
        lda #MODE
        sta SCREEN_MODE
@wait:
        inc seed
        jsr next_step
        lda pressed
        and #BUTTON_START | BUTTON_A
        beq @wait
        lda #<blank_text
        ldx #>blank_text
        ldy #56
        jsr print_title

new_run:
        ldx #SLOTS - 1
@erase:
        stx slot
        lda kinds,x
        beq @free
        jsr erase_obstacle
@free:
        ldx slot
        dex
        bpl @erase
        lda #0
        sta jump
        sta height
        sta steps
        ldx #3
@score:
        sta digits,x
        dex
        bpl @score
        jsr draw_score
        lda #2
        sta speed
        lda #60
        sta gap
        lda #<title_text
        ldx #>title_text
        jsr print_message

play:
        jsr next_step
        inc steps
        jsr move_player
        jsr place_player
        lda scroll
        sta SCROLL_X
        jsr draw_player
        jsr move_obstacles
        jsr add_score
        lda hit
        beq play

; The run is over
        lda #<over_text
        ldx #>over_text
        jsr print_message
        lda #45
        sta temp
@pause:
        jsr next_step
        dec temp
        bne @pause
@wait:
        jsr next_step
        lda pressed
        and #BUTTON_START | BUTTON_A
        beq @wait
        jmp new_run

; Waits for the next step, then reads the buttons.
next_step:
        lda ticks
        cmp #TICKS
        bcc next_step
        lda #0
        sta ticks
        lda BUTTONS
        eor #$FF
        tax
        eor held
        stx held
        and held
        sta pressed
        rts

; ---- Character

move_player:
        clc
        lda scroll
        adc speed
        sta scroll
        ldx jump
        bne @up
        lda pressed
        and #BUTTON_A
        beq @done
@up:
        inx
        cpx #JUMP_STEPS
        bcc @store
        ldx #0
@store:
        stx jump
        lda jump_heights,x
        sta height
@done:
        rts

; Finds the column, the row and the picture of the character.
place_player:
        lda column
        sta old_column
        lda row
        sta old_row
        clc
        lda scroll
        adc #PLAYER_X
        pha
        lsr
        lsr
        lsr
        sta column
        sec
        lda #OBJECT_TOP
        sbc height
        sta row
        ldx #4                  ; the leap
        lda jump
        bne @frame
        lda steps
        lsr
        lsr
        and #2                  ; one of the two running pictures
        tax
@frame:
        pla
        and #7
        tay
        clc
        lda pictures,x
        adc shift_low,y
        sta pointer
        lda pictures + 1,x
        adc shift_high,y
        sta pointer + 1
        rts

draw_player:
        ldy #0
        sty count
@column:
        clc
        lda column
        adc count
        and #31
        ora #PLANE_1
        sta VIDEO_COLUMN
        lda row
        sta VIDEO_ROW
        ldx #OBJECT_ROWS
@byte:
        lda (pointer),y
        sta VIDEO_WRITE
        iny
        dex
        bne @byte
        inc count
        lda count
        cmp #3
        bne @column

; Clears what the old picture leaves uncovered: its first column, then some rows above or below.
        lda old_column
        cmp column
        beq @rows
        ora #PLANE_1
        ldx old_row
        ldy #OBJECT_ROWS
        jsr clear_run
@rows:
        sec
        lda row
        sbc old_row
        beq @done
        bcc @rising
        ldx old_row
        bcs @clear              ; always
@rising:
        eor #$FF
        adc #1                  ; the carry is clear
        pha
        clc
        lda row
        adc #OBJECT_ROWS
        tax
        pla
@clear:
        sta temp
        stx text_row
        ldy #2
@next:
        sty count
        clc
        lda old_column
        adc count
        and #31
        ora #PLANE_1
        ldx text_row
        ldy temp
        jsr clear_run
        ldy count
        dey
        bpl @next
@done:
        rts

; Writes Y zeros downwards from row X. A holds the column and the plane.
clear_run:
        sta VIDEO_COLUMN
        stx VIDEO_ROW
        lda #0
@byte:
        sta VIDEO_WRITE
        dey
        bne @byte
        rts

; ---- Obstacles

; Removes the obstacles that left the screen, looks for a hit and adds new obstacles.
move_obstacles:
        lda #0
        sta hit
        ldx #SLOTS - 1
@slot:
        stx slot
        lda kinds,x
        beq @next
        lda columns,x
        asl
        asl
        asl
        sec
        sbc scroll              ; position on the screen, modulo 256
        cmp #200
        bcc @on_screen
        cmp #241
        bcs @next               ; still partly visible on the left
        jsr erase_obstacle
        jmp @next
@on_screen:
        sec
        sbc #PLAYER_X - 9
        cmp #19
        bcs @next
        ldy kinds,x
        lda height
        cmp clearances - 1,y
        bcs @next
        inc hit
@next:
        ldx slot
        dex
        bpl @slot

        sec
        lda gap
        sbc speed
        sta gap
        bcc @add
        rts
@add:
        jsr random
        and #63
        ldx speed
        clc
@longer:
        adc #48                 ; time to land and jump again, at any speed
        dex
        bne @longer
        sta gap
        ldx #SLOTS - 1
@find:
        lda kinds,x
        beq @found
        dex
        bpl @find
        rts
@found:
        clc
        lda scroll
        adc #175                ; just beyond the right edge
        lsr
        lsr
        lsr
        sta columns,x
        lda seed
        and #1
        tay
        iny
        tya
        sta kinds,x
        lda obstacles_low - 1,y
        sta pointer
        lda obstacles_high - 1,y
        sta pointer + 1
        ldy #0
        lda columns,x
        jsr @half
        lda columns,x
        clc
        adc #1
        and #31
@half:
        sta VIDEO_COLUMN
        lda #OBJECT_TOP
        sta VIDEO_ROW
        lda #OBJECT_ROWS
        sta count
@byte:
        lda (pointer),y
        sta VIDEO_WRITE
        iny
        dec count
        bne @byte
        rts

; Erases and frees the obstacle of slot X.
erase_obstacle:
        lda #0
        sta kinds,x
        lda columns,x
        pha
        ldx #OBJECT_TOP
        ldy #OBJECT_ROWS
        jsr clear_run
        pla
        clc
        adc #1
        and #31
        ldx #OBJECT_TOP
        ldy #OBJECT_ROWS
        jmp clear_run

random:
        lda seed
        bne @shift
        lda #$5D
@shift:
        lsr
        bcc @store
        eor #$B8
@store:
        sta seed
        rts

; ---- Score and messages

; One point every eight steps. The speed grows every hundred points.
add_score:
        lda steps
        and #7
        bne @done
        ldx #3
@digit:
        inc digits,x
        lda digits,x
        cmp #10
        bcc draw_score
        lda #0
        sta digits,x
        cpx #2
        bne @carry
        lda speed
        cmp #FASTEST
        bcs @carry
        inc speed
@carry:
        dex
        bpl @digit
        bmi draw_score          ; always: 9999 becomes 0000
@done:
        rts

draw_score:
        lda #SCORE_COLUMN
        sta text_column
        lda #MESSAGE_ROW
        sta text_row
        ldx #0
@digit:
        stx count
        clc
        lda digits,x
        adc #1                  ; the first letter of the font is the blank
        jsr print_letter
        ldx count
        inx
        cpx #4
        bne @digit
        rts

print_title:
        sty text_row
        ldy #4
        bne print
print_message:
        ldy #MESSAGE_ROW
        sty text_row
        ldy #1
; Prints eleven letters. A and X give the address of the text.
print:
        sty text_column
        sta pointer
        stx pointer + 1
        ldy #0
@letter:
        sty count
        lda (pointer),y
        jsr print_letter
        ldy count
        iny
        cpy #MESSAGE_SIZE
        bne @letter
        rts

; Draws letter A in both planes and moves to the next column.
print_letter:
        asl
        asl
        asl
        sta temp
        lda text_column
        jsr @plane
        lda text_column
        ora #PLANE_1
        jsr @plane
        inc text_column
        rts
@plane:
        sta VIDEO_COLUMN
        lda text_row
        sta VIDEO_ROW
        ldx temp
        ldy #8
@byte:
        lda font,x
        sta VIDEO_WRITE
        inx
        dey
        bne @byte
        rts

; ---- Scene

clear_video:
        ldx #63                 ; 32 columns in each plane
@column:
        txa
        lsr                     ; the lowest bit chooses the plane
        bcc @plane_0
        ora #PLANE_1
@plane_0:
        sta VIDEO_COLUMN
        lda #0
        sta VIDEO_ROW
        tay
@byte:
        sta VIDEO_WRITE
        iny
        bne @byte
        dex
        bpl @column
        rts

draw_scene:
        ldx #31
@column:
        txa
        jsr ground_column       ; plane 0: the joints between the stones
        txa
        ora #PLANE_1            ; plane 1: the stones, two shades darker
        sta VIDEO_COLUMN
        lda #FLOOR
        sta VIDEO_ROW
        ldy #30
        lda #$FF
@stone:
        sta VIDEO_WRITE
        dey
        bne @stone
; Line under the messages
        stx VIDEO_COLUMN
        ldy #$DE
        sty VIDEO_ROW
        sta VIDEO_WRITE
        dex
        bpl @column

        ldx #STARS - 1
@star:
        lda star_columns,x
        sta VIDEO_COLUMN
        lda star_rows,x
        sta VIDEO_ROW
        lda #$10
        sta VIDEO_WRITE
        lda star_middles,x
        sta VIDEO_WRITE
        lda #$10
        sta VIDEO_WRITE
        dex
        bpl @star
        rts

ground_column:
        sta VIDEO_COLUMN
        and #1
        sta temp
        lda #FLOOR
        sta VIDEO_ROW
        ldy #0
@joint:
        tya
        and #7
        asl
        ora temp
        stx count
        tax
        lda joints,x
        sta VIDEO_WRITE
        ldx count
        iny
        cpy #30
        bne @joint
        rts

        .include "lantern_run_art.inc"

pictures:       .addr run_a, run_b, leap
shift_low:
        .repeat 8, shift
        .byte <(shift * 72)
        .endrepeat
shift_high:
        .repeat 8, shift
        .byte >(shift * 72)
        .endrepeat
obstacles_low:  .byte <rock, <post
obstacles_high: .byte >rock, >post
clearances:     .byte 10, 18    ; height of the character that avoids each obstacle

; 40 pixels high in the middle
jump_heights:
        .repeat JUMP_STEPS, step
        .byte (40 * 256 - 40 * (step - 16) * (step - 16)) / 256
        .endrepeat

; Two rows of stones, two bytes wide
joints:
        .byte $FF, $FF, $80, $00, $80, $00, $80, $00
        .byte $FF, $FF, $00, $80, $00, $80, $00, $80

STARS = 12
star_columns:   .byte 1, 4, 7, 9, 12, 14, 17, 19, 22, 25, 27, 30
star_rows:      .byte 30, 22, 44, 27, 36, 20, 25, 46, 32, 21, 40, 26
star_middles:   .byte $38, $10, $10, $38, $10, $38, $10, $10, $38, $10, $38, $10

title_text:     .byte "LANTERN RUN"
start_text:     .byte "PRESS START"
over_text:      .byte " GAME OVER "
blank_text:     .byte "           "
