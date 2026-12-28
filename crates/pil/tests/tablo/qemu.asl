// Derleme: iasl -f -p qemu qemu.asl  (-f: _BIX paketine yersiz bir hata veriyor)
// QEMU sınaması: ilk okumada dolan, sonra azalmış ve boşalan bir pil.
DefinitionBlock ("", "SSDT", 2, "DENEME", "PIL", 0x00000001)
{
    Scope (\_SB)
    {
        Name (KACI, Zero)
        Device (BAT0)
        {
            Name (_HID, EisaId ("PNP0C0A"))
            Method (_STA, 0, NotSerialized) { Return (0x1F) }
            Method (_BIX, 0, NotSerialized) { Return (Package (0x14)
            {
                Zero, One, 0x0FA0, 0x0DAC, One, 0x2EE0, 0x64, 0x32, 0x7B, 0x000186A0,
                0xFFFFFFFF, 0xFFFFFFFF, 0x03E8, 0x01F4, One, One, "DENEME", "1", "LION", "QEMU"
            }) }
            Method (_BST, 0, Serialized)
            {
                KACI++
                If ((KACI < 0x02)) { Return (Package (0x04) { 0x02, 0x02BC, 0x0B5E, 0x2EE0 }) }
                Return (Package (0x04) { One, 0x01F4, 0x0140, 0x2EE0 })
            }
        }
        Device (ADP1)
        {
            Name (_HID, "ACPI0003")
            Method (_PSR, 0, NotSerialized) { Return ((KACI < 0x02)) }
        }
    }
}
