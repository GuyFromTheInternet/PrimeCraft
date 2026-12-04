package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.ArrayList;
import java.util.Random;
import net.minecraft.Facing;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

public class PistonArmTile extends Tile {
    private Icon headIcon;
    private Icon iconSticky;
    private Icon iconBack;
    private Icon iconSide;

    public PistonArmTile(int id) {
        super(id, Material.piston);
        this.setSoundType(SOUND_STONE);
        this.setDestroyTime(0.5F);
    }

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + "_top_normal");
        this.iconSticky = register.registerIcon(this.getTextureName() + "_top_sticky");
        this.iconBack = this.icon;
        this.iconSide = register.registerIcon(this.getTextureName() + "_side");
    }

    /** Forces the texture of the head's front face, while a moving piston head is drawn for a specific piston. */
    public void setHeadTexture(Icon headIcon) {
        this.headIcon = headIcon;
    }

    public void clearHeadTexture() {
        this.headIcon = null;
    }

    public void onRemove(Level level, int x, int y, int z) {
        super.onRemove(level, x, y, z);
        int data = level.getData(x, y, z);
        int facing = Facing.OPPOSITE_FACING[getFacingFromData(data)];
        x += Facing.STEP_X[facing];
        y += Facing.STEP_Y[facing];
        z += Facing.STEP_Z[facing];
        int old = level.getTile(x, y, z);
        if (old == Tile.pistonBase.id || old == Tile.pistonStickyBase.id) {
            data = level.getData(x, y, z);
            if (PistonBaseTile.isArmOut(data)) {
                Tile.tiles[old].spawnResources(level, x, y, z, data);
                level.setTile(x, y, z, 0);
            }
        }
    }

    public Icon getTexture(int face, int data) {
        int facing = getFacingFromData(data);
        if (face == facing) {
            if (this.headIcon != null) {
                return this.headIcon;
            } else {
                return (data & 8) != 0 ? this.iconSticky : this.icon;
            }
        } else {
            return face == Facing.OPPOSITE_FACING[facing] ? this.iconBack : this.iconSide;
        }
    }

    /** The side texture; the arm's rod is a strip of it. */
    public Icon getSideIcon() {
        return this.iconSide;
    }

    public int getRenderShape() {
        return 17;
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        return false;
    }

    public boolean mayPlace(Level level, int x, int y, int z, int face) {
        return false;
    }

    public int getResourceCount(Random random) {
        return 0;
    }

    public void addAABBs(Level level, int x, int y, int z, AABB box, ArrayList<AABB> boxes) {
        int data = level.getData(x, y, z);
        switch (getFacingFromData(data)) {
            case 0:
                this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 0.25F, 1.0F);
                super.addAABBs(level, x, y, z, box, boxes);
                this.setShape(0.375F, 0.25F, 0.375F, 0.625F, 1.0F, 0.625F);
                super.addAABBs(level, x, y, z, box, boxes);
                break;
            case 1:
                this.setShape(0.0F, 0.75F, 0.0F, 1.0F, 1.0F, 1.0F);
                super.addAABBs(level, x, y, z, box, boxes);
                this.setShape(0.375F, 0.0F, 0.375F, 0.625F, 0.75F, 0.625F);
                super.addAABBs(level, x, y, z, box, boxes);
                break;
            case 2:
                this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 0.25F);
                super.addAABBs(level, x, y, z, box, boxes);
                this.setShape(0.25F, 0.375F, 0.25F, 0.75F, 0.625F, 1.0F);
                super.addAABBs(level, x, y, z, box, boxes);
                break;
            case 3:
                this.setShape(0.0F, 0.0F, 0.75F, 1.0F, 1.0F, 1.0F);
                super.addAABBs(level, x, y, z, box, boxes);
                this.setShape(0.25F, 0.375F, 0.0F, 0.75F, 0.625F, 0.75F);
                super.addAABBs(level, x, y, z, box, boxes);
                break;
            case 4:
                this.setShape(0.0F, 0.0F, 0.0F, 0.25F, 1.0F, 1.0F);
                super.addAABBs(level, x, y, z, box, boxes);
                this.setShape(0.375F, 0.25F, 0.25F, 0.625F, 0.75F, 1.0F);
                super.addAABBs(level, x, y, z, box, boxes);
                break;
            case 5:
                this.setShape(0.75F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
                super.addAABBs(level, x, y, z, box, boxes);
                this.setShape(0.0F, 0.375F, 0.25F, 0.75F, 0.625F, 0.75F);
                super.addAABBs(level, x, y, z, box, boxes);
        }

        this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
    }

    public void updateShape(LevelSource level, int x, int y, int z) {
        int data = level.getData(x, y, z);
        switch (getFacingFromData(data)) {
            case 0:
                this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 0.25F, 1.0F);
                break;
            case 1:
                this.setShape(0.0F, 0.75F, 0.0F, 1.0F, 1.0F, 1.0F);
                break;
            case 2:
                this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 0.25F);
                break;
            case 3:
                this.setShape(0.0F, 0.0F, 0.75F, 1.0F, 1.0F, 1.0F);
                break;
            case 4:
                this.setShape(0.0F, 0.0F, 0.0F, 0.25F, 1.0F, 1.0F);
                break;
            case 5:
                this.setShape(0.75F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
        }
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        int facing = getFacingFromData(level.getData(x, y, z));
        int tile = level.getTile(x - Facing.STEP_X[facing], y - Facing.STEP_Y[facing], z - Facing.STEP_Z[facing]);
        if (tile != Tile.pistonBase.id && tile != Tile.pistonStickyBase.id) {
            level.setTile(x, y, z, 0);
        } else {
            Tile.tiles[tile].neighborChanged(level, x - Facing.STEP_X[facing], y - Facing.STEP_Y[facing], z - Facing.STEP_Z[facing], type);
        }
    }

    public static int getFacingFromData(int data) {
        return data & 7;
    }
}
