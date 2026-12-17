"""Attribute on-CPU leaf samples of a macOS `sample` file to the nearest non-system caller. Usage: attribute.py FILE"""
import re, sys, collections
lines = open(sys.argv[1]).read().splitlines()
start = next(i for i, l in enumerate(lines) if l.startswith("Call graph:")) + 1
end = next(i for i, l in enumerate(lines) if "Total number in stack" in l)
node = re.compile(r"^([ +!:|]*?)(\d+) (.*?)(?:  \(in ([^)]*)\))?(?: \+ [\d,]+)?\s*(?:\[0x[0-9a-f,]+\])?\s*$")
stack = []  # (col, name, lib, count, child_sum)
self_by_leaf = []  # (chain names, self count)
def flush(depth):
    while len(stack) > depth:
        col, name, lib, count, kids = stack.pop()
        own = count - kids
        if own > 0: self_by_leaf.append(([s[1] for s in stack] + [name], [s[2] for s in stack] + [lib], own))
        if stack: stack[-1][4:5] = [stack[-1][4] + count]
for l in lines[start:end]:
    m = node.match(l)
    if not m: continue
    col = len(m.group(1)); count = int(m.group(2)); name = m.group(3); lib = m.group(4) or ""
    while stack and stack[-1][0] >= col: flush(len(stack) - 1)
    stack.append([col, name, lib, count, 0])
flush(0)
idle = ("cvwait", "kevent", "mutexwait", "__recvfrom", "__psynch", "workq_kernreturn", "mach_msg")
total = sum(c for n, _, c in self_by_leaf if not any(i in n[-1] for i in idle))
agg = collections.Counter()
for names, libs, own in self_by_leaf:
    if any(i in names[-1] for i in idle): continue
    leaf = names[-1]
    sysleaf = libs[-1] in ("libsystem_malloc.dylib", "libsystem_platform.dylib", "libsystem_kernel.dylib", "libdyld.dylib")
    owner = next((n for n, lb in zip(reversed(names[:-1]), reversed(libs[:-1])) if lb.startswith("torviello-engine") and "tokio" not in n and "poll" not in n), None) if sysleaf else leaf
    kind = "malloc/free" if libs[-1] == "libsystem_malloc.dylib" else leaf if sysleaf else "code"
    agg[(kind, re.sub(r"::h[0-9a-f]{16}$", "", owner or "?")[:95])] += own
print("on-cpu samples", total)
for (kind, owner), c in agg.most_common(30): print(f"{c/total*100:5.1f}%  {kind:14} {owner}")
