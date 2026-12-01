ENTRY(_start)

PHDRS
{
    kernel PT_LOAD FLAGS(7);
}

SECTIONS
{
    . = 0x00100000;

    .boot : ALIGN(8)
    {
        KEEP(*(.multiboot2))
    } :kernel

    .text : ALIGN(16)
    {
        KEEP(*(.text._start))
        *(.text .text.*)
    } :kernel

    .rodata : ALIGN(16)
    {
        *(.rodata .rodata.* .rodata*)
    } :kernel

    .data : ALIGN(16)
    {
        *(.data .data.* .data* .data.rel.ro*)
    } :kernel

    .bss : ALIGN(16)
    {
        __bss_start = .;
        *(.bss .bss.* .bss* .bss.rel.ro* .dynbss)
        *(COMMON)
        __bss_end = .;
    } :kernel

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