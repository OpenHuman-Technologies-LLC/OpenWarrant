#!/usr/bin/env python3
"""Structural skill/discovery audit only; this does not simulate a model.

The core plugin ships no skill. The optional `openwarrant-skills` plugin
carries Matt Pocock's skills unchanged (bytes pinned by VENDORED.md) and three
user-only wrappers that keep the house rules.
"""
from pathlib import Path
import hashlib,json,re,sys
ROOT=Path(__file__).resolve().parents[2]
PLUGIN=ROOT/'plugins/openwarrant-skills'
VENDORED_SKILLS={'grilling','grill-me','code-review'}
WRAPPERS={'war-grill','war-review','war-handoff'}

def vendored_table():
    rows={}
    for line in (PLUGIN/'VENDORED.md').read_text().splitlines():
        if not line.startswith('| `'):continue
        cells=[c.strip().strip('`') for c in line.strip().strip('|').split('|')]
        assert len(cells)==3 and re.fullmatch(r'[0-9a-f]{64}',cells[2]),line
        rows[cells[0]]=cells[2]
    return rows

def check():
    # The core ships no skill.
    assert not (ROOT/'.claude/skills').exists(),'core ships .claude/skills'
    assert not (ROOT/'.agents/skills').exists(),'core ships .agents/skills'
    core=json.loads((ROOT/'.claude-plugin/plugin.json').read_text())
    assert 'skills' not in core,'core plugin.json names skills'
    market=json.loads((ROOT/'.claude-plugin/marketplace.json').read_text())
    assert {p['name']:p['source'] for p in market['plugins']}=={'openwarrant':'./','openwarrant-skills':'./plugins/openwarrant-skills'},market
    meta=json.loads((PLUGIN/'.claude-plugin/plugin.json').read_text())
    assert meta["name"]=="openwarrant-skills",meta
    # Vendored bytes match VENDORED.md; nothing unlisted hides in a vendored skill.
    table=vendored_table()
    assert re.search(r'commit `[0-9a-f]{40}`',(PLUGIN/'VENDORED.md').read_text()),'VENDORED.md names no full commit sha'
    for rel,want in table.items():
        got=hashlib.sha256((PLUGIN/rel).read_bytes()).hexdigest()
        assert got==want,f'vendored file edited: {rel}'
    for name in VENDORED_SKILLS:
        files={str(p.relative_to(PLUGIN)) for p in (PLUGIN/'skills'/name).rglob('*') if p.is_file()}
        assert files<=set(table),(name,files-set(table))
        assert f'skills/{name}/SKILL.md' in table,name
    license=(PLUGIN/'LICENSE.mattpocock').read_text()
    assert 'Copyright (c) 2026 Matt Pocock' in license and 'MIT License' in license
    # Wrappers keep the house rules and are user-only.
    shipped={p.parent.name for p in (PLUGIN/'skills').glob('*/SKILL.md')}
    assert shipped==VENDORED_SKILLS|WRAPPERS,shipped
    links=words=0
    for name in sorted(WRAPPERS):
        p=PLUGIN/'skills'/name/'SKILL.md';s=p.read_text();head=s.split('---',2)[1]
        assert f'name: {name}\n' in head,name
        assert 'description:' in head,name
        assert 'disable-model-invocation: true' in head,name
        assert '—' not in s,name
        assert len(s.splitlines())<=120,name
        words+=len(s.split())
        for target in re.findall(r'\]\(([^)]+)\)',s):
            if '://' not in target and not target.startswith('#'):
                assert (p.parent/target.split('#')[0]).is_file(),(name,target)
                links+=1
    prompts=json.loads((Path(__file__).parent/'prompts.json').read_text())
    assert len(prompts)==11 and len({x['prompt'] for x in prompts})==11
    assert {x['route'] for x in prompts}=={'war-grill','none'}
    print(json.dumps({'status':'PASS','scope':'structural-discovery-links-not-model-behavior','core_skills':0,'vendored_files':len(table),'wrappers':len(WRAPPERS),'links':links,'wrapper_words':words,'prompt_cases_prepared':len(prompts),'model_prompt_evaluation':'NOT RUN','harness_activation':'NOT RUN'},sort_keys=True))

if __name__=='__main__':
    try:check()
    except (AssertionError,OSError,ValueError) as e:
        print('FAIL:',e,file=sys.stderr);sys.exit(1)
