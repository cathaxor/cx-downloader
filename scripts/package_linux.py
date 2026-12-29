#!/usr/bin/env python3
"""Build native DEB/RPM and a type-2 AppImage from one glibc-baseline binary.
Requires dpkg-deb, rpmbuild, mksquashfs, and the AppImage type2 runtime.
"""
import argparse
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
from package_extensions import stage_extensions

REPO=Path(__file__).resolve().parents[1]
VERSION=(REPO/'VERSION').read_text().strip()
DESKTOP='''[Desktop Entry]
Type=Application
Name=CX Downloader
Comment=Fast, modern download manager with browser capture
Exec=cx-downloader
Icon=com.cxdownloader.app
Terminal=false
Categories=Network;FileTransfer;
StartupNotify=true
'''

def install_tree(root,binary,ytdlp=None):
    app=root/'usr/lib/cx-downloader';app.mkdir(parents=True)
    shutil.copy2(binary,app/'cx-downloader');(app/'cx-downloader').chmod(0o755)
    if ytdlp and ytdlp.is_file():
        hbin=app/'bin';hbin.mkdir(parents=True,exist_ok=True)
        shutil.copy2(ytdlp,hbin/'yt-dlp');(hbin/'yt-dlp').chmod(0o755)
    stage_extensions(REPO,app)
    bindir=root/'usr/bin';bindir.mkdir(parents=True)
    (bindir/'cx-downloader').symlink_to('../lib/cx-downloader/cx-downloader')
    (bindir/'download_craft').symlink_to('cx-downloader')
    desktop=root/'usr/share/applications/com.cxdownloader.app.desktop';desktop.parent.mkdir(parents=True);desktop.write_text(DESKTOP)
    icon=root/'usr/share/icons/hicolor/256x256/apps/com.cxdownloader.app.png';icon.parent.mkdir(parents=True);shutil.copy2(REPO/'assets/icon.png',icon)
    docs=root/'usr/share/doc/cx-downloader';docs.mkdir(parents=True)
    for name in ['LICENSE','PORTABLE-BUILDS.md','RELEASE-NOTES.md']:shutil.copy2(REPO/name,docs/name)
    for item in (REPO/'assets/fonts').glob('OFL-*.txt'):shutil.copy2(item,docs/item.name)
    shutil.copy2(REPO/'NOTICE.md',docs/'NOTICE.md')
    for item in (REPO/'licenses').glob('*.txt'):shutil.copy2(item,docs/item.name)

def main():
    p=argparse.ArgumentParser()
    p.add_argument('--binary',type=Path,required=True)
    p.add_argument('--runtime',type=Path,required=True)
    p.add_argument('--ytdlp',type=Path,default=None)
    p.add_argument('--output',type=Path,default=Path('dist'))
    p.add_argument('--rpmbuild',default='rpmbuild')
    p.add_argument('--mksquashfs',default='mksquashfs')
    a=p.parse_args();a.output=a.output.resolve();a.output.mkdir(parents=True,exist_ok=True)
    binary=a.binary.resolve()
    symbols=subprocess.run(['objdump','-T',str(binary)],capture_output=True,text=True,check=True).stdout
    versions={tuple(map(int,v.split('.'))) for v in re.findall(r'GLIBC_([0-9.]+)',symbols)}
    maximum=max(versions)
    if maximum>(2,28):raise SystemExit(f'Binary needs glibc {maximum}; build with cargo zigbuild --target x86_64-unknown-linux-gnu.2.28')
    with tempfile.TemporaryDirectory(prefix='cx-downloader-linux-') as temp:
        temp=Path(temp);root=temp/'root';install_tree(root,binary,a.ytdlp)
        control=root/'DEBIAN';control.mkdir()
        (control/'control').write_text(f'''Package: cx-downloader
Version: {VERSION}
Section: net
Priority: optional
Architecture: amd64
Maintainer: CX Downloader contributors <noreply@cxdownloader.local>
Homepage: https://github.com/cathaxor/cx-downloader
Depends: libc6 (>= 2.28), libgcc-s1, libx11-6, libxcb1, libxkbcommon0, libgl1, libwayland-client0, xdg-utils
Recommends: libglib2.0-bin
Description: CX Downloader desktop download manager
 High-speed multi-connection download manager with Chrome, Edge, Brave and Firefox integration,
 media download support, resumable transfers and per-user helper installation.
''')
        deb=a.output/f'cx-downloader_{VERSION}_amd64.deb'
        subprocess.run(['dpkg-deb','--root-owner-group','--build',str(root),str(deb)],check=True)
        shutil.rmtree(control)
        top=temp/'rpm';(top/'SPECS').mkdir(parents=True)
        spec=top/'SPECS/cx-downloader.spec'
        spec.write_text(f'''Name: cx-downloader
Version: {VERSION}
Release: 1
Summary: Desktop download manager with browser capture
License: MIT AND OFL-1.1
URL: https://github.com/cathaxor/cx-downloader
BuildArch: x86_64
AutoReqProv: no
Requires: glibc >= 2.28, libgcc, libX11, libxcb, libxkbcommon, mesa-libGL, wayland-libs, xdg-utils
%global debug_package %{{nil}}
%global _build_id_links none
%global __os_install_post %{{nil}}
%description
CX Downloader desktop download manager with Chrome, Edge, Brave and Firefox capture.
%install
mkdir -p %{{buildroot}}
cp -a "{root}/usr" %{{buildroot}}/
%files
/usr/bin/cx-downloader
/usr/bin/download_craft
/usr/lib/cx-downloader
/usr/share/applications/com.cxdownloader.app.desktop
/usr/share/icons/hicolor/256x256/apps/com.cxdownloader.app.png
%doc /usr/share/doc/cx-downloader
''')
        subprocess.run([a.rpmbuild,'--define',f'_topdir {top}','--define','_binary_payload w9.gzdio','-bb',str(spec)],check=True)
        rpm=next((top/'RPMS').rglob('*.rpm'));shutil.copy2(rpm,a.output/rpm.name)
        appdir=temp/'CXDownloader.AppDir';shutil.copytree(root,appdir,symlinks=True)
        (appdir/'com.cxdownloader.app.desktop').write_text(DESKTOP)
        shutil.copy2(REPO/'assets/icon.png',appdir/'com.cxdownloader.app.png')
        (appdir/'.DirIcon').symlink_to('com.cxdownloader.app.png')
        run=appdir/'AppRun';run.write_text('''#!/bin/sh
APPDIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
export APPDIR
exec "$APPDIR/usr/lib/cx-downloader/cx-downloader" "$@"
''');run.chmod(0o755)
        squash=temp/'payload.squashfs'
        subprocess.run([a.mksquashfs,str(appdir),str(squash),'-noappend','-all-root','-no-xattrs','-comp','zstd','-processors','2'],check=True)
        image=a.output/f'CXDownloader-{VERSION}-x86_64.AppImage'
        with image.open('wb') as out:
            out.write(a.runtime.read_bytes())
            with squash.open('rb') as source:shutil.copyfileobj(source,out)
        image.chmod(0o755)
        print('Built:',deb,a.output/rpm.name,image,sep='\n')

if __name__=='__main__':main()
