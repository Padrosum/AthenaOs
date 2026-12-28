// Derleme: iasl -p dizustu dizustu.asl
// ThinkPad'lerdekine benzeyen bir DSDT: pil bilgisi EC'de, HIID ile seçilen sayfalarda.
DefinitionBlock ("", "DSDT", 2, "DENEME", "DIZUSTU", 0x00000001)
{
    External (\DISI, MethodObj)
    Name (WNTF, Zero)
    If (_OSI ("Windows 2015")) { WNTF = One }
    Scope (\_SB)
    {
        Device (PCI0)
        {
            Name (_HID, EisaId ("PNP0A08"))
            Device (LPC0)
            {
                Name (_ADR, 0x00140003)
                Device (EC0)
                {
                    Name (_HID, EisaId ("PNP0C09"))
                    Name (_GPE, 0x07)
                    Name (H8DR, Zero)
                    Name (_CRS, ResourceTemplate ()
                    {
                        IO (Decode16, 0x0162, 0x0162, 0x01, 0x01, )
                        IO (Decode16, 0x0166, 0x0166, 0x01, 0x01, )
                    })
                    Method (_REG, 2, NotSerialized)
                    {
                        If ((Arg0 == 0x03)) { H8DR = Arg1 }
                    }
                    OperationRegion (ECOR, EmbeddedControl, Zero, 0x0100)
                    Field (ECOR, ByteAcc, NoLock, Preserve)
                    {
                        Offset (0x38),
                        HB0S, 7,
                        HB0A, 1,
                        Offset (0x46),
                            , 4,
                        HPAC, 1,
                        Offset (0x81),
                        HIID, 8
                    }
                    Field (ECOR, ByteAcc, NoLock, Preserve)
                    {
                        Offset (0xA0),
                        SBRC, 16,
                        SBFC, 16,
                        SBAE, 16,
                        SBRS, 16,
                        SBAC, 16,
                        SBVO, 16
                    }
                    Field (ECOR, ByteAcc, NoLock, Preserve)
                    {
                        Offset (0xA0),
                            , 15,
                        SBCM, 1,
                        SBMD, 16,
                        SBCC, 16
                    }
                    Field (ECOR, ByteAcc, NoLock, Preserve)
                    {
                        Offset (0xA0),
                        SBDC, 16,
                        SBDV, 16,
                        SBOM, 16,
                        SBSI, 16,
                        SBDT, 16,
                        SBSN, 16
                    }
                    Field (ECOR, ByteAcc, NoLock, Preserve)
                    {
                        Offset (0xA0),
                        SBDN, 128
                    }
                    Mutex (BATM, 0x07)
                    Method (GBIF, 3, NotSerialized)
                    {
                        Acquire (BATM, 0xFFFF)
                        If (Arg2)
                        {
                            HIID = (Arg0 | One)
                            Local7 = SBCM
                            Arg1 [Zero] = (Local7 ^ One)
                            HIID = Arg0
                            If (Local7) { Local1 = (SBFC * 0x0A) } Else { Local1 = SBFC }
                            Arg1 [0x02] = Local1
                            HIID = (Arg0 | 0x02)
                            If (Local7) { Local0 = (SBDC * 0x0A) } Else { Local0 = SBDC }
                            Arg1 [One] = Local0
                            Divide (Local0, 0x14, Local1, Arg1 [0x05])
                            Arg1 [0x04] = SBDV
                            Local2 = SBSN
                            Name (SERN, Buffer (0x06) { "     " })
                            Local6 = 0x04
                            While (Local2)
                            {
                                Divide (Local2, 0x0A, Local1, Local2)
                                SERN [Local6] = (Local1 + 0x30)
                                Local6--
                            }
                            Arg1 [0x0A] = SERN
                            HIID = (Arg0 | 0x04)
                            Name (BTYP, Buffer (0x05) { 0x00, 0x00, 0x00, 0x00, 0x00 })
                            Arg1 [0x09] = SBDN
                        }
                        Else
                        {
                            Arg1 [One] = 0xFFFFFFFF
                            Arg1 [0x05] = Zero
                            Arg1 [0x02] = 0xFFFFFFFF
                        }
                        Release (BATM)
                        Return (Arg1)
                    }
                    Method (GBST, 4, NotSerialized)
                    {
                        Acquire (BATM, 0xFFFF)
                        If ((Arg1 & 0x20)) { Local0 = 0x02 }
                        ElseIf ((Arg1 & 0x40)) { Local0 = One }
                        Else { Local0 = Zero }
                        If ((Arg1 & 0x0F)) {} Else { Local0 |= 0x04 }
                        HIID = Arg0
                        Local3 = SBVO
                        If (Arg2) { Local2 = (SBRC * 0x0A) } Else { Local2 = SBRC }
                        Local1 = SBAC
                        If ((Local1 >= 0x8000))
                        {
                            If ((Local0 & One)) { Local1 = (0x00010000 - Local1) } Else { Local1 = Zero }
                        }
                        ElseIf (!(Local0 & 0x02)) { Local1 = Zero }
                        If (Arg2) { Local1 = ((Local3 * Local1) / 0x03E8) }
                        Arg3 [Zero] = Local0
                        Arg3 [One] = Local1
                        Arg3 [0x02] = Local2
                        Arg3 [0x03] = Local3
                        Release (BATM)
                        Return (Arg3)
                    }
                    Device (BAT0)
                    {
                        Name (_HID, EisaId ("PNP0C0A"))
                        Name (_UID, Zero)
                        Name (_PCL, Package (0x01) { \_SB })
                        Name (B0ST, Zero)
                        Name (BT0I, Package (0x0D)
                        {
                            Zero, 0xFFFFFFFF, 0xFFFFFFFF, One, 0x2A30, Zero, Zero, One, One, "", "", "", ""
                        })
                        Name (BT0P, Package (0x04) {})
                        Method (_STA, 0, NotSerialized)
                        {
                            If (^^H8DR) { B0ST = HB0A } Else { B0ST = Zero }
                            If (B0ST) { Return (0x1F) }
                            Return (0x0F)
                        }
                        Method (_BIF, 0, NotSerialized)
                        {
                            Local7 = Zero
                            Local6 = 0x0A
                            While ((!Local7 && Local6))
                            {
                                If (HB0A)
                                {
                                    If (((HB0S & 0x0F) == 0x0F)) { Sleep (0x03E8) Local6-- }
                                    Else { Local7 = One }
                                }
                                Else { Local6 = Zero }
                            }
                            Return (GBIF (Zero, BT0I, Local7))
                        }
                        Method (_BST, 0, NotSerialized)
                        {
                            Local0 = (DerefOf (BT0I [Zero]) ^ One)
                            Return (GBST (Zero, HB0S, Local0, BT0P))
                        }
                    }
                    Device (AC)
                    {
                        Name (_HID, "ACPI0003")
                        Method (_PSR, 0, NotSerialized) { Return (HPAC) }
                    }
                }
            }
        }
    }
    Method (KOTU, 0, Serialized) { While (One) { Noop } }
    Method (OZYI, 1, NotSerialized) { Return (OZYI (Arg0 + One)) }
    Method (CESI, 0, Serialized)
    {
        Name (BUF, Buffer (0x08) { 1, 2, 3, 4, 5, 6, 7, 8 })
        CreateWordField (BUF, 0x02, WRD)
        CreateField (BUF, 0x24, 0x08, KAY)
        WRD = 0xBEEF
        Switch (ToInteger (WRD))
        {
            Case (0xBEEF) { Local0 = One }
            Default { Local0 = Zero }
        }
        Local1 = RefOf (Local0)
        Local2 = Concatenate ("a", "bc")
        Local3 = Mid (Local2, One, 0x02)
        If ((Local3 != "bc")) { Return (Zero) }
        If ((SizeOf (BUF) != 0x08)) { Return (0x02) }
        If (CondRefOf (\YOKK, Local5)) { Return (0x03) }
        Return (((KAY << 0x10) | WRD))
    }
}
