package net.minecraft.world.level.tile;

import java.util.Random;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.entity.TileEntity;
import net.minecraft.world.phys.AABB;

public class SignTile extends EntityTile {
    private Class<? extends TileEntity> clas;
    private boolean onGround;

    protected SignTile(int id, Class<? extends TileEntity> clas, boolean onGround) {
        super(id, Material.wood);
        this.onGround = onGround;
        this.clas = clas;
        float r = 0.25F;
        float h = 1.0F;
        this.setShape(0.5F - r, 0.0F, 0.5F - r, 0.5F + r, h, 0.5F + r);
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        return null;
    }

    public AABB getTileAABB(Level level, int x, int y, int z) {
        this.updateShape(level, x, y, z);
        return super.getTileAABB(level, x, y, z);
    }

    public void updateShape(LevelSource level, int x, int y, int z) {
        if (!this.onGround) {
            int face = level.getData(x, y, z);
            float h0 = 0.28125F;
            float h1 = 0.78125F;
            float w0 = 0.0F;
            float w1 = 1.0F;
            float d0 = 0.125F;
            this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
            if (face == 2) {
                this.setShape(w0, h0, 1.0F - d0, w1, h1, 1.0F);
            }

            if (face == 3) {
                this.setShape(w0, h0, 0.0F, w1, h1, d0);
            }

            if (face == 4) {
                this.setShape(1.0F - d0, h0, w0, 1.0F, h1, w1);
            }

            if (face == 5) {
                this.setShape(0.0F, h0, w0, d0, h1, w1);
            }
        }
    }

    public int getRenderShape() {
        return -1;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public boolean isSolidRender() {
        return false;
    }

    protected TileEntity newTileEntity() {
        try {
            return this.clas.newInstance();
        } catch (Exception e) {
            throw new RuntimeException(e);
        }
    }

    public int getResource(int data, Random random) {
        return Item.sign.id;
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        boolean remove = false;
        if (this.onGround) {
            if (!level.getMaterial(x, y - 1, z).isSolid()) {
                remove = true;
            }
        } else {
            int face = level.getData(x, y, z);
            remove = true;
            if (face == 2 && level.getMaterial(x, y, z + 1).isSolid()) {
                remove = false;
            }

            if (face == 3 && level.getMaterial(x, y, z - 1).isSolid()) {
                remove = false;
            }

            if (face == 4 && level.getMaterial(x + 1, y, z).isSolid()) {
                remove = false;
            }

            if (face == 5 && level.getMaterial(x - 1, y, z).isSolid()) {
                remove = false;
            }
        }

        if (remove) {
            this.spawnResources(level, x, y, z, level.getData(x, y, z));
            level.setTile(x, y, z, 0);
        }

        super.neighborChanged(level, x, y, z, type);
    }
}
