import json,sys
for p in sys.argv[1:]:
    print('==',p[-20:])
    for line in open(p):
        try: d=json.loads(line)
        except: continue
        m=d.get('message',{})
        if m.get('role')=='assistant' and isinstance(m.get('content'),list):
            for c in m['content']:
                if c.get('type')=='tool_use' and c['name']!='SubagentHandback':
                    print(' ',c['name'], json.dumps(c['input'])[-80:])
