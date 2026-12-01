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
; Page Tables for Long Mode (Identity Mapping first 1GiB, see setup_page_tables)
align 4096
p4_table:
    resb 4096
p3_table:
    resb 4096
p2_table:
    resb 4096
; Maps the first 2MiB with 4KiB pages so permissions can follow the kernel sections
; and the guard pages can be left unmapped
p1_table:
    resb 4096

; Kernel Stack, preceded by an unmapped guard page: an overflow faults instead of
; silently overwriting whatever sits below the stack.
guard_page:
    resb 4096
stack_bottom:
    resb 65536
stack_top:

; Stack for the double-fault handler (IST entry in the TSS, see gdt.rs), also behind an
; unmapped guard page.
ist_guard_page:
    resb 4096
double_fault_stack_bottom:
    resb 32768
global DOUBLE_FAULT_STACK_TOP
DOUBLE_FAULT_STACK_TOP:

; =============================================================================
; Text Section: 32-bit Entry Point
; =============================================================================
section .text progbits alloc exec nowrite align=16
bits 32
global _start
extern kernel_main
extern __rodata_start, __rodata_end, __text_start, __text_end

MULTIBOOT2_MAGIC equ 0x36d76289
EFER_MSR         equ 0xC0000080
NX_HIGH          equ 0x80000000 ; bit 63 of a page table entry, as seen in its upper dword

_start:
    ; Clear interrupts to prevent unexpected behavior during early boot setup
    cli

    ; Set up stack (use the physical address, as we are not yet in long mode)
    lea esp, [stack_top]      ; Set ESP to the top of the kernel stack
    xor ebp, ebp              ; Clear EBP to avoid using an uninitialized base pointer

    ; Keep the Multiboot2 magic (EAX) and info pointer (EBX) for kernel_main. CPUID clobbers
    ; EAX and EBX, but never EDI/ESI, which the 64-bit calling convention uses for arguments.
    mov edi, eax
    mov esi, ebx

    ; Step 0: Check that a Multiboot2 loader started us
    cmp eax, MULTIBOOT2_MAGIC
    jne .no_multiboot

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

    ; Step 5: Enable Long Mode (IA32_EFER.LME = 1) and the no-execute bit
    ; (IA32_EFER.NXE = 1), which the page tables rely on
    mov ecx, EFER_MSR
    rdmsr
    or eax, (1 << 8) | (1 << 11) ; Set LME and NXE bits
    wrmsr

    ; Step 6: Enable Paging (CR0.PG = 1) and write protection (CR0.WP = 1), so read-only
    ; pages also stop the kernel itself from writing to them
    mov eax, cr0
    or eax, (1 << 31) | (1 << 16) ; Set PG and WP bits
    mov cr0, eax

    ; Step 7: Load 64-bit GDT and Far Jump to 64-bit Code
    lgdt [gdt64.pointer]      ; Load GDT with 64-bit code segment
    jmp gdt64.code:long_mode_start ; Far jump to 64-bit entry

.no_multiboot:
    mov al, '0'
    jmp error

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
    mov al, '1'
    jmp error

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
    mov al, '2'
    jmp error

;--------------------------------------------------------------------------
; error: Prints "ERR: <al>" in the top-left corner of the VGA text buffer and halts.
; Codes: 0 = not loaded by Multiboot2, 1 = no CPUID, 2 = no long mode.
;--------------------------------------------------------------------------
error:
    mov dword [0xb8000], 0x4f524f45 ; "ER"
    mov dword [0xb8004], 0x4f3a4f52 ; "R:"
    mov dword [0xb8008], 0x4f204f20 ; "  "
    mov byte  [0xb800a], al
.halt:
    hlt
    jmp .halt

;--------------------------------------------------------------------------
; setup_page_tables: Builds identity-mapped page tables for the first 1GiB.
; The first 2MiB use 4KiB pages so permissions can follow the kernel sections (W^X):
;   .text   -> read + execute
;   .rodata -> read only, no execute
;   rest    -> read + write, no execute (data, bss, stacks, page tables, VGA, ...)
; Guard pages are left unmapped. The rest of the 1GiB uses 2MiB read/write,
; no-execute pages.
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
    mov dword [p2_table + ecx * 8 + 4], NX_HIGH
    inc ecx
    cmp ecx, 512
    jne .map_p2_table

    ; Replace the first 2MiB huge page with a PT of 4KiB pages. NX on a directory entry
    ; would apply to the whole range, so only the page entries carry it.
    mov eax, p1_table
    or eax, 0b11              ; Present + Writable
    mov [p2_table], eax
    mov dword [p2_table + 4], 0

    mov ecx, 0
.map_p1_table:
    mov ebx, ecx
    shl ebx, 12               ; address of this 4KiB page

    mov eax, ebx
    or eax, 0b11              ; default: Present + Writable
    mov edx, NX_HIGH          ;          + No-execute

    cmp ebx, __text_start
    jb .not_text
    cmp ebx, __text_end
    jae .not_text
    mov eax, ebx
    or eax, 0b1               ; .text: Present, read-only
    xor edx, edx              ;        executable
    jmp .store
.not_text:
    cmp ebx, __rodata_start
    jb .store
    cmp ebx, __rodata_end
    jae .store
    mov eax, ebx
    or eax, 0b1               ; .rodata: Present, read-only (still no-execute)
.store:
    mov [p1_table + ecx * 8], eax
    mov [p1_table + ecx * 8 + 4], edx
    inc ecx
    cmp ecx, 512
    jne .map_p1_table

    ; Unmap the guard pages (they must lie within the first 2MiB, see linker.ld)
    mov eax, guard_page
    call unmap_page
    mov eax, ist_guard_page
    call unmap_page
    ret

;--------------------------------------------------------------------------
; unmap_page: Clears the p1_table entry of the 4KiB page at address eax.
;--------------------------------------------------------------------------
unmap_page:
    shr eax, 12
    and eax, 0x1ff
    mov dword [p1_table + eax * 8], 0
    mov dword [p1_table + eax * 8 + 4], 0
    ret

; =============================================================================
; Read-Only Data: 64-bit GDT
; =============================================================================
section .rodata
gdt64:
    dq 0                      ; Null descriptor
.code: equ $ - gdt64          ; Offset of code segment
    ; 64-bit code segment descriptor:
    ; Bits: P=1, DPL=0, S=1, E=1, DC=0, RW=1, A=1, L=1, D=0, G=1
    ; A is preset: the CPU would otherwise write it back when loading CS, which faults on
    ; this read-only page now that CR0.WP is set.
    dq (1 << 40) | (1 << 43) | (1 << 44) | (1 << 47) | (1 << 53)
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

    ; kernel_main(multiboot_magic, multiboot_info): zero-extend the values kept in EDI/ESI,
    ; since the upper halves of the registers are not guaranteed across the mode switch
    mov edi, edi
    mov esi, esi
    call kernel_main

.halt_loop_64:
    hlt
    jmp .halt_loop_64
