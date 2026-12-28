#!/usr/bin/env bash
# USB aracının AppImage'ını üretir: tools/appimage/paketle.sh <çıktı klasörü>
# Ubuntu 24.04'te çalışır (GitHub Actions: .github/workflows/arac.yml). Ruby, GTK 4 ve libadwaita
# içine girer; sudo ile çalışan disk programları (sfdisk, mtools...) bilgisayardan kullanılır,
# çünkü root, kullanıcının bağladığı AppImage'ı okuyamaz.
set -euo pipefail
cd "$(dirname "$0")/../.."
cikti=$(realpath -m "${1:?çıktı klasörü}")
is=$(mktemp -d); trap 'rm -rf "$is"' EXIT
A=$is/AppDir
kutup=/usr/lib/x86_64-linux-gnu
mkdir -p "$A"/usr/{bin,lib,gems,ruby,arac/tools,share/{glib-2.0/schemas,icons,doc}} "$cikti"

# --- araç ---
cp -r tools/pencere.rb tools/kurulum.rb tools/kurulum "$A/usr/arac/tools/"
cp LICENSE "$A/usr/share/doc/"
cp tools/appimage/ortam.sh "$A/usr/"
install -m755 tools/appimage/AppRun "$A/AppRun"
cp tools/appimage/katharsisos-usb.desktop "$A/"
cp site/public/favicon.svg "$A/katharsisos-usb.svg"

# --- Ruby ve gem'ler ---
cp "$(readlink -f "$(command -v ruby)")" "$A/usr/bin/ruby"
gem install --no-document --install-dir "$A/usr/gems" adwaita -v 4.4.0
rm -rf "$A"/usr/gems/{cache,doc,build_info} "$A"/usr/gems/gems/*/{ext,test,sample}
i=0
ruby -e 'puts $:' | while read -r d; do
  [ -d "$d" ] || continue
  i=$((i + 1)); mkdir -p "$A/usr/ruby/$i"; cp -rL "$d/." "$A/usr/ruby/$i/"
done
find "$A/usr/gems" "$A/usr/ruby" -name '*.o' -delete

# --- GTK verisi ---
mkdir -p "$A/usr/lib/girepository-1.0"
cp $kutup/girepository-1.0/*.typelib "$A/usr/lib/girepository-1.0/"
[ ! -d /usr/lib/girepository-1.0 ] || cp -n /usr/lib/girepository-1.0/*.typelib "$A/usr/lib/girepository-1.0/"
cp /usr/share/glib-2.0/schemas/org.gtk.gtk4.*.xml /usr/share/glib-2.0/schemas/org.gnome.desktop.{enums,interface}*.xml \
  "$A/usr/share/glib-2.0/schemas/"
glib-compile-schemas "$A/usr/share/glib-2.0/schemas"
mkdir -p "$A/usr/share/icons/Adwaita"
cp -r /usr/share/icons/Adwaita/{index.theme,symbolic} "$A/usr/share/icons/Adwaita/"
cp $kutup/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-svg.so "$A/usr/lib/"
# Yalnız dosya adı: yükleyici, yanındaki kitaplıklar gibi $ORIGIN'den bulunur.
$kutup/gdk-pixbuf-2.0/gdk-pixbuf-query-loaders $kutup/gdk-pixbuf-2.0/2.10.0/loaders/libpixbufloader-svg.so |
  sed "s|\"$kutup/.*/|\"|; /^#/d" > "$A/usr/lib/loaders.cache"

# --- kitaplıklar ---
# Ekran kartı sürücüsüyle ya da sistemle uyuşması gerekenler bilgisayardan gelir.
disarida='^(ld-linux.*|lib(c|m|dl|rt|pthread|resolv|util|nsl|anl|BrokenLocale|stdc\+\+|gcc_s|GL|EGL|GLX|GLdispatch|GLESv2|OpenGL|drm|gbm|X11|X11-xcb|xcb|xcb-.*|wayland-.*|fontconfig|freetype|z|expat|uuid))\.so'
mapfile -t kokler < <(find "$A/usr/gems" "$A/usr/ruby" "$A/usr/lib" -name '*.so'; echo "$A/usr/bin/ruby"; ls $kutup/lib{gtk-4,adwaita-1}.so.[0-9])
if ldd "${kokler[@]}" | grep 'not found'; then echo "eksik kitaplık" >&2; exit 1; fi
ldd "${kokler[@]}" | awk '$2 == "=>" && $3 ~ /^\// { print $3 }' > "$is/liste"
ls $kutup/lib{gtk-4,adwaita-1}.so.[0-9] >> "$is/liste"
sort -u "$is/liste" | while read -r k; do
  ad=$(basename "$k")
  [[ $ad =~ $disarida ]] || { cp -L "$k" "$A/usr/lib/$ad"; echo "$k" >> "$is/alinan"; }
done
chmod -R u+w "$A"
# Kitaplık yolu dosyaların içine yazılır; LD_LIBRARY_PATH kullanılsaydı çağrılan sistem programlarını bozardı.
find "$A/usr" -type f \( -name '*.so' -o -name '*.so.*' -o -path '*/bin/ruby' \) | while read -r f; do
  patchelf --force-rpath --set-rpath "\$ORIGIN/$(realpath --relative-to="$(dirname "$f")" "$A/usr/lib")" "$f"
done

# --- içine giren paketlerin lisansları ---
{ readlink -f "$(command -v ruby)"; cat "$is/alinan"; } | while read -r f; do
  dpkg -S "$(readlink -f "$f")" 2>/dev/null || dpkg -S "*/$(basename "$(readlink -f "$f")")" 2>/dev/null || true
done | sed 's/:.*//' | sort -u | while read -r p; do
  [ ! -e "/usr/share/doc/$p/copyright" ] || cp -L "/usr/share/doc/$p/copyright" "$A/usr/share/doc/$p.txt"
done
echo "lisans: $(ls "$A/usr/share/doc" | wc -l) dosya"

# --- AppImage ---
indir() { curl -fsSL --retry 3 -o "$is/$1" "$2"; echo "$3  $is/$1" | sha256sum -c -; }
indir appimagetool https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
  ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
indir runtime https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
  2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
chmod +x "$is/appimagetool"
ARCH=x86_64 "$is/appimagetool" --appimage-extract-and-run --no-appstream --runtime-file "$is/runtime" \
  "$A" "$cikti/KatharsisOS-USB-x86_64.AppImage"
(cd "$cikti" && sha256sum KatharsisOS-USB-x86_64.AppImage > SHA256SUMS && ls -lh && cat SHA256SUMS)
