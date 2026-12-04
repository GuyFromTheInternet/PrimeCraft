package net.minecraft.world.level.tile;

import java.util.ArrayList;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

/**
 * A steel scaffold tube. It is drawn as a thin post where the tube carries on up or down (or stands alone), and as a
 * thin rail at mid height to every scaffold tube beside it, so a grid of them reads as frame scaffolding. The data
 * value picks the paint: 0 blue, 1 yellow.
 */
public class ScaffoldTile extends Tile {
    public static final int RENDER_SHAPE = 18;
    /** The tube runs between these block-space coordinates across its length. */
    public static final float LO = 0.4375F;
    public static final float HI = 0.5625F;
    private Icon yellowIcon;

    public ScaffoldTile(int id) {
        super(id, Material.metal);
    }

    public void registerIcons(IconRegister register) {
        super.registerIcons(register);
        this.yellowIcon = register.registerIcon(this.getTextureName() + "_yellow");
    }

    public Icon getTexture(int face, int data) {
        return (data & 1) == 1 ? this.yellowIcon : this.icon;
    }

    private boolean tube(LevelSource level, int x, int y, int z) {
        return level.getTile(x, y, z) == this.id;
    }

    /** Whether the tube at this position has a vertical post: it does where the tube runs on up or down, or stands alone. */
    public boolean hasPost(LevelSource level, int x, int y, int z) {
        return this.tube(level, x, y + 1, z)
            || this.tube(level, x, y - 1, z)
            || !this.tube(level, x - 1, y, z) && !this.tube(level, x + 1, y, z) && !this.tube(level, x, y, z - 1) && !this.tube(level, x, y, z + 1);
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public int getRenderShape() {
        return RENDER_SHAPE;
    }

    /** The bounds of every part of the tube at this position, for picking and the selection outline. */
    public void updateShape(LevelSource level, int x, int y, int z) {
        boolean w = this.tube(level, x - 1, y, z);
        boolean e = this.tube(level, x + 1, y, z);
        boolean n = this.tube(level, x, y, z - 1);
        boolean s = this.tube(level, x, y, z + 1);
        boolean post = this.hasPost(level, x, y, z);
        float y0 = post ? 0.0F : LO;
        float y1 = post ? 1.0F : HI;
        this.setShape(w ? 0.0F : LO, y0, n ? 0.0F : LO, e ? 1.0F : HI, y1, s ? 1.0F : HI);
    }

    public void updateDefaultShape() {
        this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        this.updateShape(level, x, y, z);
        AABB box = super.getAABB(level, x, y, z);
        this.updateDefaultShape();
        return box;
    }

    /** Collides with the post and each rail separately, so the gaps between tubes stay open. */
    public void addAABBs(Level level, int x, int y, int z, AABB box, ArrayList<AABB> boxes) {
        boolean w = this.tube(level, x - 1, y, z);
        boolean e = this.tube(level, x + 1, y, z);
        boolean n = this.tube(level, x, y, z - 1);
        boolean s = this.tube(level, x, y, z + 1);
        if (this.hasPost(level, x, y, z)) {
            addPart(x, y, z, LO, 0.0F, LO, HI, 1.0F, HI, box, boxes);
        }

        if (w || e) {
            addPart(x, y, z, w ? 0.0F : LO, LO, LO, e ? 1.0F : HI, HI, HI, box, boxes);
        }

        if (n || s) {
            addPart(x, y, z, LO, LO, n ? 0.0F : LO, HI, HI, s ? 1.0F : HI, box, boxes);
        }
    }

    private static void addPart(int x, int y, int z, float x0, float y0, float z0, float x1, float y1, float z1, AABB box, ArrayList<AABB> boxes) {
        AABB part = AABB.newTemp(x + x0, y + y0, z + z0, x + x1, y + y1, z + z1);
        if (box.intersects(part)) {
            boxes.add(part);
        }
    }
}
