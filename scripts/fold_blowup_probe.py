import os, sys
d = os.environ.get('FOLD_PROBE_DIR', '/tmp/fold_probe/') + '/'
os.makedirs(d, exist_ok=True)
L = int(sys.argv[1]); B = int(sys.argv[2])
s = "game P { target: dmg, edition: 1 }\n"
s += "fn f%d(x: u8) -> u8 { return x }\n" % L
for k in range(L - 1, -1, -1):
    s += "fn f%d(x: u8) -> u8 {\n" % k
    for j in range(B):
        s += "  let a%d = f%d(x +%% %d)\n" % (j, k + 1, j)
    s += "  return %s\n}\n" % " ^ ".join("a%d" % j for j in range(B))
s += "let T: u8[16] = [for i in 0..16: f0(i)]\nvar o: u8 = 0\nvar t: u8 = 0\nscene S {\n  every frame {\n    o = T[t]\n    t = (t + 1) % 16\n  }\n  loop { yield }\n}\nstart S\n"
open(d + 'p.ldh', 'w').write(s)
open(d + 'tests.ldh', 'w').write('test F1 "x" {\n  tick 20\n}\n')
