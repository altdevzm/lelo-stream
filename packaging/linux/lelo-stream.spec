Name:           lelo-stream
Version:        %{?_version:%{_version}}%{!?_version:1.0.6}
Release:        1%{?dist}
Summary:        Professional Live Video Production, Audio Mixing, NLE & Church Presentation Studio
License:        Proprietary
URL:            https://github.com/altdevzm/lelo-stream
Requires:       ffmpeg

%description
Lelo Stream is a native Rust + egui + wgpu live video production, multi-platform
streaming, DAW audio mixing, non-linear video editing, colour grading, sports
scoreboard, and church worship presentation studio.

%install
install -Dm755 %{_sourcedir}/lelo-stream %{buildroot}/usr/bin/lelo-stream
install -Dm644 %{_sourcedir}/com.altdevzm.LeloStream.desktop %{buildroot}/usr/share/applications/com.altdevzm.LeloStream.desktop
install -Dm644 %{_sourcedir}/com.altdevzm.LeloStream.metainfo.xml %{buildroot}/usr/share/metainfo/com.altdevzm.LeloStream.metainfo.xml
install -Dm644 %{_sourcedir}/com.altdevzm.LeloStream.svg %{buildroot}/usr/share/icons/hicolor/scalable/apps/com.altdevzm.LeloStream.svg
install -Dm644 %{_sourcedir}/lelo_logo.png %{buildroot}/usr/share/icons/hicolor/256x256/apps/com.altdevzm.LeloStream.png

%files
/usr/bin/lelo-stream
/usr/share/applications/com.altdevzm.LeloStream.desktop
/usr/share/metainfo/com.altdevzm.LeloStream.metainfo.xml
/usr/share/icons/hicolor/scalable/apps/com.altdevzm.LeloStream.svg
/usr/share/icons/hicolor/256x256/apps/com.altdevzm.LeloStream.png
