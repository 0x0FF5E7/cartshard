; Test cartridge: starts, counts its interrupts and checks that they leave its registers alone.

        .include "gamate.inc"

        .zeropage
started:        .res 1          ; 20
irqs:           .res 1          ; 21
received:       .res 1          ; 22
damaged:        .res 1          ; 23

        cartridge_header start, nmi, irq

        .code
start:
        lda #1
        sta started
        sta IRQ_ENABLE
@loop:
        lda BUTTONS
        and #BUTTON_A
        sta IRQ_ENABLE          ; 0 while A is held
        lda #$5A
        ldx #$A5
        ldy #$3C
        nop
        nop
        nop
        cmp #$5A
        bne @bad
        cpx #$A5
        bne @bad
        cpy #$3C
        beq @loop
@bad:
        inc damaged
        jmp @loop

; The BIOS saves A and Y here.
irq:
        inc irqs
        lda #0
        tay
        rts

; The BIOS saves only A here.
nmi:
        lda LINK_BYTE
        sta received
        rts
