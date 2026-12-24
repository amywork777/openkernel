"""The schema a STEP file really declares, read from its header, and the check that it is the one its name claims."""
import re
def declared(data):
 """'Ap214', 'Ap242' or the raw text of FILE_SCHEMA, from the bytes of a STEP file."""
 head=data[:data.index(b'ENDSEC')].decode('latin-1');found=re.findall(r"FILE_SCHEMA\s*\(\s*\((.*?)\)\s*\)\s*;",head,re.S);assert len(found)==1,'one FILE_SCHEMA expected'
 names=re.findall(r"'([^']*)'",found[0]);assert len(names)==1,names;name=' '.join(names[0].split())
 if re.match(r'AUTOMOTIVE_DESIGN\b',name) and (('{' not in name) or re.search(r'\b10303 214\b',name)):return 'Ap214'
 if re.match(r'AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF\b',name) and (('{' not in name) or re.search(r'\b10303 442\b',name)):return 'Ap242'
 return name
def claimed(name):
 found=re.search(r'-(Ap214|Ap242)\.step$',str(name));assert found,f'no schema in the name {name}';return found[1]
def check(path):
 got=declared(path.read_bytes());assert got==claimed(path.name),f'{path.name} declares {got}';return got
