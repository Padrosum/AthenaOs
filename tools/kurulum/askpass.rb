#!/usr/bin/env ruby
# frozen_string_literal: true
# sudo'nun çağırdığı küçük program: parolayı açık olan kurulum penceresine sorar (kopru.rb).
require "socket"

parola = UNIXSocket.open(ENV.fetch("KATHARSIS_PAROLA_YUVASI"), &:read)
exit 1 if parola.empty?
puts parola
