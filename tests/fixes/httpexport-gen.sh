#!/bin/bash
# 128 MB to download and, on Windows (the fix is Windows-only), a server for it, run from outside this folder so the
# test can delete it. Waits until it listens, with its port in httpexport-port.txt.
head -c 134217728 /dev/urandom > httpexport.bin
if [ "$OS" = Windows_NT ]; then
  here=$(cygpath -w "$PWD")
  (cd /tmp && powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$here\\httpexport-serve.ps1" \
    "$here\\httpexport.bin" "$here\\httpexport-port.txt" > /dev/null 2>&1 &)
  for _ in $(seq 600); do
    [ -e httpexport.bin.ready ] && break
    sleep 0.1
  done
  [ -e httpexport.bin.ready ] || echo "httpexport: the server didn't start" >&2
fi
