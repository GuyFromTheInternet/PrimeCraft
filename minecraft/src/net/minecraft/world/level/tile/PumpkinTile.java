package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import util.Mth;

public class PumpkinTile extends Tile {
    private boolean lit;

    private Icon iconSide;
    private Icon iconFace;
    private Icon iconFaceUnlit;

    protected PumpkinTile(int id, boolean lit) {
        super(id, Material.vegetable);
        this.setTicking(true);
        this.lit = lit;
        // A jack-o'-lantern's light comes out of its carved face only.
        facedLight[id] = lit;
    }

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + "_top");
        this.iconSide = register.registerIcon(this.getTextureName() + "_side");
        this.iconFaceUnlit = register.registerIcon(this.getTextureName() + "_face_off");
        this.iconFace = this.lit ? register.registerIcon(this.getTextureName() + "_face_on") : this.iconFaceUnlit;
    }

    public Icon getTexture(int face, int data) {
        if (face == 1) {
            return this.icon;
        }

        if (face == 0) {
            return this.icon;
        }

        Icon t = this.iconFace;

        if (data == 2 && face == 2) {
            return t;
        } else if (data == 3 && face == 5) {
            return t;
        } else if (data == 0 && face == 3) {
            return t;
        } else {
            return data == 1 && face == 4 ? t : this.iconSide;
        }
    }

    /** Only a jack-o'-lantern's carved face glows. */
    public int getGlow(LevelSource level, int x, int y, int z, int face) {
        return this.getItemGlow(face, level.getData(x, y, z));
    }

    public int getItemGlow(int face, int data) {
        return this.lit && this.getTexture(face, data) == this.iconFace ? lightEmission[this.id] : 0;
    }

    public Icon getTexture(int face) {
        if (face == 1) {
            return this.icon;
        } else if (face == 0) {
            return this.icon;
        } else {
            return face == 3 ? this.iconFaceUnlit : this.iconSide;
        }
    }

    public void onPlace(Level level, int x, int y, int z) {
        super.onPlace(level, x, y, z);
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        int t = level.getTile(x, y, z);
        return (t == 0 || Tile.tiles[t].material.isReplaceable()) && level.isSolidTile(x, y - 1, z);
    }

    public void setPlacedBy(Level level, int x, int y, int z, Mob by) {
        int dir = Mth.floor(by.yRot * 4.0F / 360.0F + 2.5) & 3;
        level.setData(x, y, z, dir);
    }
}
