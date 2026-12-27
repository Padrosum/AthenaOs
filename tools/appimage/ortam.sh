# AppImage içindeki Ruby ve GTK'nın yolları. $A: AppImage'ın kökü.
u=$A/usr
RUBYLIB=
for d in "$u"/ruby/*/; do RUBYLIB=$RUBYLIB${RUBYLIB:+:}${d%/}; done
export RUBYLIB
unset RUBYOPT BUNDLE_GEMFILE
export GEM_HOME="$u/gems" GEM_PATH="$u/gems"
export PATH="$u/bin:$PATH" # içinde yalnız ruby var; askpass.rb de onu bulur
export GI_TYPELIB_PATH="$u/lib/girepository-1.0"
export GSETTINGS_SCHEMA_DIR="$u/share/glib-2.0/schemas"
export GDK_PIXBUF_MODULE_FILE="$u/lib/loaders.cache"
export XDG_DATA_DIRS="$u/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
# Sertifikalar bilgisayardan; yeri dağıtıma göre değişir.
if [ -z "${SSL_CERT_FILE:-}" ]; then
  for s in /etc/ssl/certs/ca-certificates.crt /etc/pki/tls/certs/ca-bundle.crt /etc/ssl/ca-bundle.pem /etc/ssl/cert.pem; do
    if [ -r "$s" ]; then export SSL_CERT_FILE="$s"; break; fi
  done
fi
