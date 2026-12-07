# Your texture pack

PrimeCraft ships no Mojang textures. Every texture it draws comes from the first of these that has it:

1. **The Java PrimeCraft's textures**, when `PRIMECRAFT_REFERENCE_TEXTURES` names the Java project's folder. This is
   for comparing pictures with the Java game while the port is checked, and it reads them where they are.
2. **A PNG in this folder**, at the texture's path.
3. **A placeholder** generated from the name. It is the same picture every time for the same name, coloured to
   suggest the thing (stone grey, grass green).

So the game runs complete with this folder empty.

To use a texture pack, unzip it here. The paths are the ones the Java PrimeCraft reads:

```text
assets/pack/textures/blocks/stone.png     PrimeCraft's split textures
assets/pack/textures/items/apple.png
assets/pack/mob/pig.png                   b1.7.3's own
assets/pack/font/default.png
assets/pack/environment/rain.png
```

Any resolution works, as in the Java PrimeCraft. A light source's texture can have an emission map beside it
(`glowstone_e.png` for `glowstone.png`).

To convert a pack made for b1.7.3's old sheets, use the Java PrimeCraft's splitter:
`java tools/TextureSplitter.java --pack old.zip new.zip`.

Nothing here is committed: `.gitignore` keeps everything in this folder out of git except this README.
