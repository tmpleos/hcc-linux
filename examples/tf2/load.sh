#!/bin/sh
# Load libtf2.so into a running TF2. TF2 must have been started with -insecure.
dir=$(dirname "$(realpath "$0")")
pid=$(pgrep -n -x tf_linux64) || { echo "TF2 is not running" >&2; exit 1; }
tr '\0' '\n' < /proc/$pid/cmdline | grep -qx -- -insecure ||
  { echo "refusing: start TF2 with -insecure (VAC ban risk)" >&2; exit 1; }
exec sudo gdb -q -batch -p "$pid" \
  -ex "set \$h = ((void*(*)(const char*,int))dlopen)(\"$dir/libtf2.so\", 2)" \
  -ex 'set $v = ((void*(*)(const char*,int))dlopen)("libvstdlib.so", 6)' \
  -ex 'set $t = ((void*(*)(const char*,int))dlopen)("libtier0.so", 6)' \
  -ex 'set $s = (void*(*)(void*,const char*))dlsym' \
  -ex 'print ((long(*)(void*,void*))$s($h,"TF2Init"))($s($v,"CreateInterface"), $s($t,"Msg"))'
