# Slice u6 (after r4) — `ghost` explains why it cannot run, instead of printing bubblewrap's error

Found by using it: after a kernel update without a reboot, `emrac ghost` died with `bwrap: Can't make
overlay mount on (null) ... No such device`. The cause (the running kernel's modules were removed, so the
overlay filesystem cannot load) is nowhere in that line.

## What it does

Before anything is downloaded, after the plan is shown and confirmed, `ghost` asks the machine two
questions and explains a "no" in words, in colour, on standard error:

- **Overlay filesystem:** `/proc/filesystems` lists `overlay`, or it does not. If not: is the module on
  disk for the running kernel (then `sudo modprobe overlay`), and if not, are there other kernels on disk
  (then the kernel was updated after boot: reboot, into the update of the same flavour when there is
  one), or none (a kernel built without overlayfs)?
- **User namespaces:** `/proc/sys/user/max_user_namespaces` is `0`: say so, name the sysctl.

The output has the headline, a table of what was seen (running kernel, what is on disk, why), and
numbered things to do, wrapped to 78 columns. It ends with "nothing was downloaded, installed or
changed". `--dry-run` does not ask the kernel, so it still works. The diagnosis is a pure function of
the facts (`ghost::diagnose`), read from the machine by `ghost::kernel_facts`.

## Not done

Failures that only show up inside the run (a package that needs `/opt`, a full disk) still print what
the tool printed; `capsule` and the program checks use bubblewrap without an overlay and are not asked.

## Tests

The diagnosis: nothing wrong when overlay is loaded (loaded or built in); a kernel updated since boot is
named, with the update of the same flavour as the thing to reboot into and another flavour not offered;
no module anywhere; module on disk but not loaded; user namespaces off first; reading this machine does
not panic. The wrapping. Real run on this machine, which is in exactly that state: the explanation, in
colour, with the reboot target named.
