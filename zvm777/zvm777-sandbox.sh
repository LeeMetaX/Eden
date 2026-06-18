#!/usr/bin/env bash
# run-vm.sh — boot the agent base image as a locked-down, ephemeral, container-like VM.
#
# Security model (defense in depth):
#   • full-system QEMU  -> real kernel/device isolation (unlike proot)
#   • snapshot=on       -> EPHEMERAL: every write is discarded on shutdown (immutable base)
#   • user/NAT net      -> guest gets internet via NAT but is unreachable inbound and
#                          cannot see your host LAN; flip RESTRICT=1 for OFFLINE
#   • -sandbox on …     -> seccomp-confines the QEMU process itself (limits damage from a
#                          hypothetical QEMU escape: no new privs, no spawn, no resourcectl)
#   • runs as your user -> never sudo this; QEMU stays unprivileged
#   • -m/-smp caps      -> bounded RAM/CPU
#
# usage:  bash run-vm.sh [base.qcow2]
#         RESTRICT=1 bash run-vm.sh base.qcow2     # fully offline (no egress at all)
#         VM_MEM=2048 VM_CPUS=4 bash run-vm.sh
set -euo pipefail

IMG="${1:-agent.qcow2}"
MEM="${VM_MEM:-1024}"
CPUS="${VM_CPUS:-2}"
[ -f "$IMG" ] || { echo "✗ base image not found: $IMG  (build it once first — see build guide)"; exit 1; }

# hardware acceleration if the kernel exposes KVM (rooted phone / PC); else pure emulation
ACCEL="tcg"; CPU="max"
if [ -w /dev/kvm ]; then ACCEL="kvm"; CPU="host"; echo "✓ KVM available — near-native speed"
else echo "ℹ no /dev/kvm — running TCG software emulation (correct, but slow on a phone)"; fi

# firmware: aarch64 'virt' needs UEFI. point FW at your edk2 build if autodetect misses.
FW="${FW:-$(ls /usr/share/qemu/edk2-aarch64-code.fd \
                /usr/share/AAVMF/AAVMF_CODE.fd \
                "$PREFIX"/share/qemu/edk2-aarch64-code.fd 2>/dev/null | head -1 || true)}"
[ -n "$FW" ] && BIOS=(-bios "$FW") || { echo "⚠ no edk2 UEFI firmware found — set FW=/path/to/edk2-aarch64-code.fd"; BIOS=(); }

# networking: NAT by default; RESTRICT=1 cuts ALL egress (offline sandbox)
if [ "${RESTRICT:-0}" = "1" ]; then
  NET=(-netdev "user,id=n0,restrict=on" -device virtio-net-pci,netdev=n0)
  echo "🔒 network: OFFLINE (restrict=on)"
else
  NET=(-netdev "user,id=n0" -device virtio-net-pci,netdev=n0)
  echo "🌐 network: NAT (internet out, no inbound, no host-LAN)"
fi

# optional 9p share for swarm task/result I/O (set by swarm.mjs vm-mode).
# guest mounts it with:  mount -t 9p -o trans=virtio swarmio /mnt/io
# then reads /mnt/io/task.txt and writes /mnt/io/result.json
SHARE=()
if [ -n "${VM_SHARE:-}" ]; then
  SHARE=(-virtfs "local,path=$VM_SHARE,mount_tag=swarmio,security_model=mapped-xattr,id=io")
  echo "📁 share: $VM_SHARE -> guest tag 'swarmio'"
fi

echo "▶ booting $IMG  [accel=$ACCEL cpu=$CPU mem=${MEM}M cpus=$CPUS ephemeral]"
exec qemu-system-aarch64 \
  -machine virt,gic-version=max \
  -accel "$ACCEL" -cpu "$CPU" -smp "$CPUS" -m "$MEM" \
  "${BIOS[@]}" \
  -drive "if=virtio,format=qcow2,file=$IMG,snapshot=on" \
  "${NET[@]}" \
  "${SHARE[@]}" \
  -object rng-random,filename=/dev/urandom,id=rng0 -device virtio-rng-pci,rng=rng0 \
  -sandbox on,obsolete=deny,elevateprivileges=deny,spawn=deny,resourcecontrol=deny \
  -nodefaults -no-reboot \
  -nographic -serial mon:stdio
