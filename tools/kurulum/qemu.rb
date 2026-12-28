# frozen_string_literal: true
# `dene`: imajı ya da belleği QEMU'da USB bellek olarak açar. `snapshot=on` yazılanları
# geçici bir katmana koyar; asıl imaj ya da aygıt değişmez.
require "fileutils"
require "shellwords"
require "tmpdir"

module Kurulum
  class Qemu
    KODLAR = %w[
      /usr/share/edk2/x64/OVMF_CODE.4m.fd
      /usr/share/OVMF/OVMF_CODE_4M.fd
      /usr/share/edk2/ovmf/OVMF_CODE.fd
    ].freeze

    def initialize(komut, ekran, ekransiz: false)
      @komut = komut
      @ekran = ekran
      @ekransiz = ekransiz
    end

    def self.komut_satiri(hedef, kod, degiskenler, ekransiz:)
      kvm = File.writable?("/dev/kvm") ? %w[-enable-kvm -cpu host] : []
      ["qemu-system-x86_64", "-M", "q35,pcspk-audiodev=ses", "-audiodev", "none,id=ses", "-nodefaults",
       "-vga", "std", "-m", "2G", "-rtc", "base=localtime", "-net", "none", *kvm,
       "-drive", "if=pflash,format=raw,readonly=on,file=#{kod}",
       "-drive", "if=pflash,format=raw,file=#{degiskenler}",
       "-drive", "if=none,id=usb,format=raw,snapshot=on,file=#{hedef.gsub(",", ",,")}",
       "-device", "qemu-xhci,id=xhci", "-device", "usb-storage,bus=xhci.0,drive=usb,bootindex=0",
       "-serial", "stdio", *(ekransiz ? %w[-display none] : [])]
    end

    def ac(hedef, kuru: false)
      kod = ENV["OVMF"] || KODLAR.find { |k| File.file?(k) }
      raise Hata, "OVMF bulunamadı (paket: edk2-ovmf / ovmf); ya da OVMF=yol verin." unless kod

      Dir.mktmpdir("katharsis-dene-") do |dizin|
        degiskenler = File.join(dizin, "vars.fd")
        argv = Qemu.komut_satiri(hedef, kod, degiskenler, ekransiz: @ekransiz)
        next @ekran.yaz("  [kuru] #{argv.shelljoin}") if kuru

        FileUtils.cp(kod.sub("_CODE", "_VARS"), degiskenler)
        FileUtils.chmod(0o600, degiskenler)
        @ekran.yaz("QEMU açılıyor (yazılanlar saklanmaz). Kapatmak için: ShutDown;")
        raise Hata, "QEMU hata ile kapandı." unless @komut.akit(*argv)
      end
    end
  end
end
