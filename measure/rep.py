# Measuring branch only: say what the graphics card's allocator holds whenever it grows.
import sys
how = sys.argv[2]
p = sys.argv[1] + "/crates/lucent-render/src/lib.rs"; s = open(p, encoding="utf-8").read()
a = "        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());\n"
assert a in s
s = s.replace(a, a + '''        { static MAX: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        if let Some(r) = self.device.generate_allocator_report() { let now = r.total_reserved_bytes as u64; if MAX.swap(now, std::sync::atomic::Ordering::Relaxed) != now { let mut v: Vec<_> = r.allocations.iter().map(|a| (a.size, a.name.clone())).collect(); v.sort(); v.reverse(); eprintln!("REP {}x{} reserved {}K used {}K blocks {:?} top {:?} inside {:?}", self.config.width, self.config.height, now/1024, r.total_allocated_bytes/1024, r.blocks.iter().map(|b| b.size/1024).collect::<Vec<_>>(), v.iter().take(8).map(|(s,n)| format!("{n}={}K", s/1024)).collect::<Vec<_>>(), r.blocks.iter().map(|b| { let mut m = std::collections::BTreeMap::<String, u64>::new(); for a in &r.allocations[b.allocations.clone()] { *m.entry(a.name.clone()).or_default() += a.size; } let mut m: Vec<_> = m.into_iter().map(|(n, s)| (s/1024, n)).collect(); m.sort(); m.reverse(); m.truncate(6); format!("[{}K: {m:?}]", b.size/1024) }).collect::<Vec<_>>()); } } }
''', 1)
if how.startswith("alloc"):
    n = how[5:]; b = "memory_hints: wgpu::MemoryHints::MemoryUsage"; assert b in s
    s = s.replace(b, f"memory_hints: wgpu::MemoryHints::Manual {{ suballocated_device_memory_block_size: ({n} << 20)..({n} << 20) }}")
open(p, "w", encoding="utf-8", newline="\n").write(s)
