#!/usr/bin/env ruby
# frozen_string_literal: true
# KatharsisOS USB aracının penceresi: `ruby tools/pencere.rb`
# Bütün işi uçbirimdeki araç (kurulum.rb) yapar; denetimler ve güvenlik kuralları ortaktır.
begin
  require "adwaita"
rescue LoadError
  abort "Pencere için adwaita gem'i gerekiyor: gem install --user-install adwaita\n" \
        "(GTK 4 ve libadwaita kurulu olmalı.) Penceresiz araç: ruby tools/kurulum.rb yardim"
end
require_relative "kurulum"
require_relative "kurulum/kopru"
require_relative "kurulum/pencere"

if $PROGRAM_NAME == __FILE__
  abort "sudo ile çalıştırmayın; gerektiğinde pencere kendisi sorar." if Process.uid.zero?

  uygulama = Adwaita::Application.new("uk.padrosum.KatharsisOSKurulum", :default_flags)
  uygulama.signal_connect("activate") { |u| u.active_window ? u.active_window.present : Kurulum::Pencere.new(u).ac }
  exit uygulama.run([])
end
