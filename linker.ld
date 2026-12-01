ENTRY(_start)

PHDRS
{
    rodata PT_LOAD FLAGS(4); /* R   */
    text   PT_LOAD FLAGS(5); /* R-X */
    data   PT_LOAD FLAGS(6); /* RW- */
}

SECTIONS
{
    . = 0x00100000;

    /* boot.asm maps each region below with matching page permissions (W^X), so every
       region starts and ends on a 4KiB boundary. */

    __rodata_start = .;

    .boot : ALIGN(8)
    {
        KEEP(*(.multiboot2))
    } :rodata

    .rodata : ALIGN(16)
    {
        *(.rodata .rodata.* .rodata*)
    } :rodata

    __rodata_end = ALIGN(4096);

    .text : ALIGN(4096)
    {
        __text_start = .;
        KEEP(*(.text._start))
        *(.text .text.*)
    } :text

    __text_end = ALIGN(4096);

    .data : ALIGN(4096)
    {
        *(.data .data.* .data* .data.rel.ro*)
    } :data

    .bss : ALIGN(16)
    {
        __bss_start = .;
        *(.bss .bss.* .bss* .bss.rel.ro* .dynbss)
        *(COMMON)
        __bss_end = .;
    } :data

    __kernel_end = ALIGN(4096);

    /* boot.asm maps the kernel with 4KiB pages only within the first 2MiB. */
    ASSERT(__kernel_end <= 0x200000, "kernel image must fit in the first 2 MiB")

    /DISCARD/ :
    {
        *(.debug_*)
        *(.eh_frame*)
        *(.hash)
        *(.gnu.hash)
        *(.dynsym)
        *(.dynstr)
        *(.dynamic)
        *(.rela*)
        *(.got*)
        *(.plt*)
        *(.note*)
        *(.comment)
    }
}