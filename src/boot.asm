; =============================================================================
; Multiboot2 Header
; =============================================================================
section .multiboot2 progbits alloc noexec nowrite align=8
mb2_header_start:
    dd 0xE85250D6
    dd 0
    dd mb2_header_end - mb2_header_start
    dd -(0xE85250D6 + 0 + (mb2_header_end - mb2_header_start))
    dw 0
    dw 0
    dd 8
mb2_header_end:

; =============================================================================
; BSS Section: Stack and Page Tables
; =============================================================================
section .bss nobits alloc noexec write align=4096
; Page Tables for Long Mode (Identity Mapping first 1GiB using 2MiB pages)
align 4096
p4_table:
    resb 4096
p3_table:
    resb 4096
p2_table:
    resb 4096
; Maps the first 2MiB with 4KiB pages so the stack guard page can be left unmapped
p1_table:
    resb 4096

; Kernel Stack, preceded by an unmapped guard page: an overflow faults instead of
; silently overwriting whatever sits below the stack.
guard_page:
    resb 4096
stack_bottom:
    resb 65536
stack_top:

; =============================================================================
; Text Section: 32-bit Entry Point
; =============================================================================
section .text progbits alloc exec nowrite align=16
bits 32
global _start
extern kernel_main

_start:
    ; Clear interrupts to prevent unexpected behavior during early boot setup
    cli

    ; Set up stack (use the physical address, as we are not yet in long mode)
    lea esp, [stack_top]      ; Set ESP to the top of the kernel stack
    xor ebp, ebp              ; Clear EBP to avoid using an uninitialized base pointer

    ; Step 1: Check for Long Mode Support
    call check_cpuid
    call check_long_mode

    ; Step 2: Set Up Page Tables
    call setup_page_tables

    ; Step 3: Enable PAE (CR4.PAE = 1)
    mov eax, cr4
    or eax, (1 << 5)          ; Set PAE bit
    mov cr4, eax

    ; Step 4: Load PML4 Address into CR3
    mov eax, p4_table
    mov cr3, eax

    ; Step 5: Enable Long Mode (IA32_EFER.LME = 1)
    mov ecx, 0xC0000080       ; IA32_EFER MSR
    rdmsr
    or eax, (1 << 8)          ; Set LME bit
    wrmsr

    ; Step 6: Enable Paging (CR0.PG = 1)
    mov eax, cr0
    or eax, (1 << 31)         ; Set PG bit
    mov cr0, eax

    ; Step 7: Load 64-bit GDT and Far Jump to 64-bit Code
    lgdt [gdt64.pointer]      ; Load GDT with 64-bit code segment
    jmp gdt64.code:long_mode_start ; Far jump to 64-bit entry

;--------------------------------------------------------------------------
; check_cpuid: Verifies CPUID is available.
;--------------------------------------------------------------------------
check_cpuid:
    pushfd
    pop eax
    mov ecx, eax
    xor eax, 1 << 21          ; Flip ID bit
    push eax
    popfd
    pushfd
    pop eax
    push ecx
    popfd
    xor eax, ecx
    jz .no_cpuid
    ret
.no_cpuid:
    ; Handle error (e.g., print message and halt)
    hlt

;--------------------------------------------------------------------------
; check_long_mode: Uses CPUID to verify long mode is supported.
;--------------------------------------------------------------------------
check_long_mode:
    mov eax, 0x80000000
    cpuid
    cmp eax, 0x80000001
    jb .no_long_mode
    mov eax, 0x80000001
    cpuid
    test edx, 1 << 29         ; Check LM (Long Mode) bit
    jz .no_long_mode
    ret
.no_long_mode:
    ; Handle error (e.g., print message and halt)
    hlt

;--------------------------------------------------------------------------
; setup_page_tables: Builds identity-mapped page tables for the first 1GiB
; (4KiB pages for the first 2MiB, 2MiB huge pages for the rest).
;--------------------------------------------------------------------------
setup_page_tables:
    ; Link PML4 -> PDPT
    mov eax, p3_table
    or eax, 0b11              ; Present + Writable
    mov [p4_table], eax

    ; Link PDPT -> PD
    mov eax, p2_table
    or eax, 0b11              ; Present + Writable
    mov [p3_table], eax

    ; Map each PD entry to a 2MiB huge page (512 entries = 1GiB)
    mov ecx, 0
.map_p2_table:
    mov eax, 0x200000         ; 2MiB
    mul ecx
    or eax, 0b10000011        ; Present + Writable + Huge Page
    mov [p2_table + ecx * 8], eax
    inc ecx
    cmp ecx, 512
    jne .map_p2_table

    ; Replace the first 2MiB huge page with a PT of 4KiB pages (identity mapped)
    mov eax, p1_table
    or eax, 0b11              ; Present + Writable
    mov [p2_table], eax

    mov ecx, 0
.map_p1_table:
    mov eax, 0x1000           ; 4KiB
    mul ecx
    or eax, 0b11              ; Present + Writable
    mov [p1_table + ecx * 8], eax
    inc ecx
    cmp ecx, 512
    jne .map_p1_table

    ; Unmap the stack guard page (must lie within the first 2MiB)
    mov eax, guard_page
    shr eax, 12
    and eax, 0x1ff
    mov dword [p1_table + eax * 8], 0
    ret

; =============================================================================
; Read-Only Data: 64-bit GDT
; =============================================================================
section .rodata
gdt64:
    dq 0                      ; Null descriptor
.code: equ $ - gdt64          ; Offset of code segment
    ; 64-bit code segment descriptor:
    ; Bits: P=1, DPL=0, S=1, E=1, DC=0, RW=1, A=0, L=1, D=0, G=1
    dq (1 << 43) | (1 << 44) | (1 << 47) | (1 << 53)
.pointer:
    dw $ - gdt64 - 1          ; GDT limit
    dq gdt64                  ; GDT base address (64-bit)

; =============================================================================
; Text Section: 64-bit Code
; =============================================================================
section .text
bits 64
long_mode_start:
    ; Now in 64-bit long mode.
    ; Reload data segment registers with a valid selector (0x10 or similar)
    ; The GDT above only has a code segment, so you might need to add a data segment.
    ; For simplicity, we'll use the null descriptor (0x00) which is allowed in 64-bit mode.
    mov ax, 0
    mov ss, ax
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax

    ; Set up a 64-bit stack (using the same stack area)
    lea rsp, [rel stack_top]  ; Use RIP-relative addressing for 64-bit

    ; Pass control to your 64-bit C kernel
    call kernel_main

.halt_loop_64:
    hlt
    jmp .halt_loop_64