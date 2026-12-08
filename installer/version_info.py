"""Écrit le fichier d'informations de version Windows de l'exe (propriétés → Détails) pour PyInstaller."""
import sys

v = sys.argv[1]
out = sys.argv[2]
t = tuple(int(x) for x in v.split(".")) + (0,)
open(out, "w", encoding="utf-8").write(f"""VSVersionInfo(
  ffi=FixedFileInfo(filevers={t}, prodvers={t}, mask=0x3f, flags=0x0, OS=0x40004, fileType=0x1, subtype=0x0, date=(0, 0)),
  kids=[
    StringFileInfo([StringTable('040C04B0', [
      StringStruct('CompanyName', 'Kidou Software'),
      StringStruct('FileDescription', 'OpenDeck'),
      StringStruct('FileVersion', '{v}'),
      StringStruct('InternalName', 'OpenDeck'),
      StringStruct('LegalCopyright', 'Licence MIT'),
      StringStruct('OriginalFilename', 'OpenDeck.exe'),
      StringStruct('ProductName', 'OpenDeck'),
      StringStruct('ProductVersion', '{v}')])]),
    VarFileInfo([VarStruct('Translation', [1036, 1200])])
  ]
)
""")
