; bootrepl2.asm — 512-byte boot REPL with a REAL-TIME status bar.
; Row 0 is painted directly into VGA text memory (0xB800:0000) and refreshed
; ~18x/sec from the BIOS timer tick, independent of typing -> live status.
;   nasm -f bin bootrepl2.asm -o bootrepl2.img
;   qemu-system-i386 -drive format=raw,file=bootrepl2.img
bits 16
org 0x7c00

buf equ 0x7e00

start:
    cli
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7c00
    sti

    mov ax, 0x0003        ; 80x25 text mode (clears)
    int 0x10
    mov dx, 0x0100        ; cursor -> row 1, col 0 (leave row 0 for status)
    call setcur
    xor  ch, ch           ; cursor start = scan line 0
    mov  cl, 15           ; cursor end   = scan line 15 (full block)
    call curshape
    mov si, banner
    call puts

main_loop:
    mov si, prompt
    call puts
    mov di, buf
.poll:
    call status           ; repaint live status bar (real time)
    mov  ah, 0x01
    int  0x16             ; key waiting? ZF=1 if none
    jz   .poll            ; idle -> keep refreshing status
    xor  ah, ah
    int  0x16             ; consume key -> AL
    cmp  al, 13
    je   .enter
    cmp  al, 8
    je   .bs
    cmp  al, 32
    jb   .poll
    mov  bx, di
    sub  bx, buf
    cmp  bx, 62
    jae  .poll
    stosb
    call putc
    jmp  .poll
.bs:
    cmp  di, buf
    je   .poll
    dec  di
    mov  al, 8
    call putc
    mov  al, ' '
    call putc
    mov  al, 8
    call putc
    jmp  .poll
.enter:
    xor  al, al
    stosb
    mov  al, 13
    call putc
    mov  al, 10
    call putc
    call dispatch
    jmp  main_loop

; ---- live status bar: "metal-repl  tick=XXXX" on row 0, white-on-blue ------
status:
    pusha
    push es
    push ds
    mov  ax, 0x0040       ; BIOS data area
    mov  ds, ax
    mov  cx, [0x006C]     ; timer tick, low word (~18.2 Hz)
    pop  ds
    mov  ax, 0xB800       ; VGA text buffer
    mov  es, ax
    xor  di, di
    mov  si, statlbl
.lbl:
    lodsb
    test al, al
    jz   .num
    mov  ah, 0x1F
    stosw
    jmp  .lbl
.num:
    mov  bx, cx
    mov  cx, 4
.hex:
    rol  bx, 4
    mov  al, bl
    and  al, 0x0F
    add  al, '0'
    cmp  al, '9'
    jbe  .ok
    add  al, 7
.ok:
    mov  ah, 0x1F
    stosw
    loop .hex
    pop  es
    popa
    ret

; ---- command dispatch ------------------------------------------------------
dispatch:
    cmp  byte [buf], 0
    je   .done
    mov  si, buf
    mov  di, cmd_help
    call streq
    jc   .help
    mov  si, buf
    mov  di, cmd_clear
    call streq
    jc   .cls
    mov  si, buf
    mov  di, cmd_reboot
    call streq
    jc   .rb
    mov  si, msg_unknown
    call puts
.done:
    ret
.help:
    mov  si, msg_help
    call puts
    ret
.cls:
    mov  ax, 0x0003
    int  0x10
    mov  dx, 0x0100
    call setcur
    xor  ch, ch           ; restore block cursor after mode reset
    mov  cl, 15
    call curshape
    ret
.rb:
    jmp  0xFFFF:0x0000

; ---- helpers ---------------------------------------------------------------
streq:
.next:
    mov  al, [si]
    mov  bl, [di]
    cmp  al, bl
    jne  .neq
    test al, al
    je   .eq
    inc  si
    inc  di
    jmp  .next
.eq:
    stc
    ret
.neq:
    clc
    ret

setcur:                    ; DH=row, DL=col
    mov  ah, 0x02
    xor  bh, bh
    int  0x10
    ret

curshape:                  ; CH=start scan, CL=end scan  (CH=0x20 -> hidden)
    mov  dx, 0x03D4
    mov  al, 0x0A
    out  dx, al
    inc  dx
    mov  al, ch
    out  dx, al
    dec  dx
    mov  al, 0x0B
    out  dx, al
    inc  dx
    mov  al, cl
    out  dx, al
    ret

movecur:                   ; DH=row, DL=col -> cursor pos via CRTC (no BIOS)
    push ax
    push bx
    push dx
    mov  al, dh           ; offset = row*80 + col
    mov  bl, 80
    mul  bl               ; AX = row*80
    xor  dh, dh
    add  ax, dx           ; AX += col
    mov  bx, ax           ; BX = linear cursor offset
    mov  dx, 0x03D4
    mov  al, 0x0E         ; cursor location high
    out  dx, al
    inc  dx
    mov  al, bh
    out  dx, al
    dec  dx
    mov  al, 0x0F         ; cursor location low
    out  dx, al
    inc  dx
    mov  al, bl
    out  dx, al
    pop  dx
    pop  bx
    pop  ax
    ret

putc:
    mov  ah, 0x0e
    xor  bx, bx
    int  0x10
    ret

puts:
    mov  ah, 0x0e
    xor  bx, bx
.next:
    lodsb
    test al, al
    jz   .done
    int  0x10
    jmp  .next
.done:
    ret

; ---- data ------------------------------------------------------------------
statlbl     db "metal-repl  tick=",0
banner      db "live status on row 0. cmds: help clear reboot", 13,10,0
prompt      db "psi> ", 0
msg_unknown db "?", 13,10,0
msg_help    db "help clear reboot", 13,10,0

cmd_help    db "help",0
cmd_clear   db "clear",0
cmd_reboot  db "reboot",0

times 510-($-$$) db 0
dw 0xAA55
