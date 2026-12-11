#!/usr/bin/env python3
"""Offline namespace, syntax, manifest and lock-graph checks; not engine tests."""
from pathlib import Path
import ast
import collections
import json
import re
import subprocess
import sys
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
PROV = json.loads((ROOT / 'upstream/PROVENANCE.json').read_text())
MAPPING = PROV['crate_names']

def check(condition, message):
    if not condition:
        raise AssertionError(message)


def main():
    meta = json.loads(subprocess.check_output(['cargo','metadata','--no-deps','--locked','--offline','--format-version','1'], cwd=ROOT))
    before = json.loads((ROOT/'validation/upstream-metadata.json').read_text())
    old = {p['name']: p for p in before['packages']}
    new = {p['name']: p for p in meta['packages']}
    check(set(new) == {MAPPING.get(n,n) for n in old}, 'workspace package names')
    def rename_feature(s):
        for a,b in sorted(MAPPING.items(),key=lambda x:-len(x[0])):
            s=re.sub(r'(?<![\w-])'+re.escape(a)+r'(?![\w-])',b,s)
        return s
    def dep_key(d, rename):
        f=rename_feature if rename else lambda x:x
        return (f(d['name']),d['kind'],d['target'],d['req'],d['optional'],d['uses_default_features'],f(d['rename']) if d['rename'] else None,tuple(sorted(f(v) for v in d['features'])),d['source'],d['registry'])
    for name, p in old.items():
        q=new[MAPPING.get(name,name)]
        check(p['version']==q['version'],f'version drift {name}')
        check(collections.Counter(dep_key(d,True) for d in p['dependencies'])==collections.Counter(dep_key(d,False) for d in q['dependencies']),f'dependency graph {name}')
        check({rename_feature(k):sorted(rename_feature(v) for v in vals) for k,vals in p['features'].items()}=={k:sorted(vals) for k,vals in q['features'].items()},f'feature graph {name}')
    print(f'PASS workspace package/dependency/feature equivalence: {len(new)} packages')
    py=tomllib.loads((ROOT/'python/pyproject.toml').read_text()); lock=tomllib.loads((ROOT/'python/uv.lock').read_text())
    check(py['project']['name']=='xi-trading','Python distribution')
    check(py['tool']['maturin']['module-name']=='xi_trading._libxi','native module')
    check(any(p['name']=='xi-trading' and p.get('source',{}).get('editable')=='.' for p in lock['package']),'editable lock package')
    check((ROOT/'python/xi_trading/__init__.py').is_file(),'Python source')
    check(not (ROOT/'python/nautilus_trader').exists(),'old import directory')
    check(any(t['name']=='xi' and 'bin' in t['kind'] for t in new['xi-cli']['targets']),'CLI binary')
    print('PASS Python package, extension, lock identity and CLI')
    counts=collections.Counter()
    for p in ROOT.rglob('*'):
        if not p.is_file() or p.is_symlink() or p.relative_to(ROOT).parts[0] in ('upstream','validation','.agent','.git','target') or '.venv' in p.parts:continue
        if p.suffix in ('.py','.pyi'):
            ast.parse(p.read_text(encoding='utf-8'),filename=str(p));counts['python']+=1
        elif p.suffix=='.toml':
            tomllib.loads(p.read_text(encoding='utf-8'));counts['toml']+=1
    print(f"PASS syntax: {counts['python']} Python/stub files, {counts['toml']} TOML files")
    lock=tomllib.loads((ROOT/'Cargo.lock').read_text())
    check(not any(p['name'] in MAPPING for p in lock['package']),'stale lock crate names')
    if len(sys.argv)>1:
        archive=Path(sys.argv[1]); import hashlib
        check(hashlib.file_digest(archive.open('rb'),'sha256').hexdigest()==PROV['archive_sha256'],'source archive digest')
        with zipfile.ZipFile(archive) as z:
            root=z.namelist()[0]
            orig=tomllib.loads(z.read(root+'Cargo.lock').decode())
            def norm(p):
                p=dict(p);p['name']=MAPPING.get(p['name'],p['name']);p['dependencies']=[rename_feature(d) for d in p.get('dependencies',[])]; return p
            def norm_new(p):
                p=dict(p);p.setdefault('dependencies',[]);return p
            canonical=lambda p:json.dumps(p,sort_keys=True)
            check(collections.Counter(canonical(norm(p)) for p in orig['package'])==collections.Counter(canonical(norm_new(p)) for p in lock['package']),'lock dependency/checksum drift')
            check(z.read(root+'LICENSE')==(ROOT/'LICENSE').read_bytes(),'license text')
            n=0
            for name in z.namelist():
                rel=name[len(root):]
                if not rel or name.endswith('/') or '/test_data/' not in '/'+rel or Path(rel).suffix in ('.rs','.py','.pyi','.md','.sh','.bash'):continue
                p=ROOT/rel
                check(p.is_file() and p.read_bytes()==z.read(name),f'fixture changed: {rel}');n+=1
            print(f'PASS Cargo.lock graph/checksums: {len(lock["package"])} package records; unchanged license and {n} data fixtures')
    else:
        print('NOTE original ZIP not supplied; byte-for-byte upstream lock/fixture checks not run')
    print('PASS static migration checks; Rust compilation and trading tests are separate mandatory gates')

if __name__=='__main__':main()
