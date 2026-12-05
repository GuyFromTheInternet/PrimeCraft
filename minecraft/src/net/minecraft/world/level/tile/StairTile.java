package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.ArrayList;
import java.util.Random;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.Vec3;
import util.Mth;

public class StairTile extends Tile {
    private Tile base;

    protected StairTile(int id, Tile base) {
        super(id, base.material);
        this.base = base;
        this.setDestroyTime(base.destroySpeed);
        this.setExplodeable(base.explosionResistance / 3.0F);
        this.setSoundType(base.soundType);
        this.setLightBlock(255);
    }

    public void updateShape(LevelSource level, int x, int y, int z) {
        this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        return super.getAABB(level, x, y, z);
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public int getRenderShape() {
        return 10;
    }

    public boolean shouldRenderFace(LevelSource level, int x, int y, int z, int face) {
        return super.shouldRenderFace(level, x, y, z, face);
    }

    public void addAABBs(Level level, int x, int y, int z, AABB box, ArrayList<AABB> boxes) {
        int dir = level.getData(x, y, z);
        if (dir == 0) {
            this.setShape(0.0F, 0.0F, 0.0F, 0.5F, 0.5F, 1.0F);
            super.addAABBs(level, x, y, z, box, boxes);
            this.setShape(0.5F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
            super.addAABBs(level, x, y, z, box, boxes);
        } else if (dir == 1) {
            this.setShape(0.0F, 0.0F, 0.0F, 0.5F, 1.0F, 1.0F);
            super.addAABBs(level, x, y, z, box, boxes);
            this.setShape(0.5F, 0.0F, 0.0F, 1.0F, 0.5F, 1.0F);
            super.addAABBs(level, x, y, z, box, boxes);
        } else if (dir == 2) {
            this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 0.5F, 0.5F);
            super.addAABBs(level, x, y, z, box, boxes);
            this.setShape(0.0F, 0.0F, 0.5F, 1.0F, 1.0F, 1.0F);
            super.addAABBs(level, x, y, z, box, boxes);
        } else if (dir == 3) {
            this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 0.5F);
            super.addAABBs(level, x, y, z, box, boxes);
            this.setShape(0.0F, 0.0F, 0.5F, 1.0F, 0.5F, 1.0F);
            super.addAABBs(level, x, y, z, box, boxes);
        }

        this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 1.0F, 1.0F);
    }

    public void animateTick(Level level, int x, int y, int z, Random random) {
        this.base.animateTick(level, x, y, z, random);
    }

    public void attack(Level level, int x, int y, int z, Player player) {
        this.base.attack(level, x, y, z, player);
    }

    public void destroy(Level level, int x, int y, int z, int data) {
        this.base.destroy(level, x, y, z, data);
    }

    public float getBrightness(LevelSource level, int x, int y, int z) {
        return this.base.getBrightness(level, x, y, z);
    }

    public int getLightColor(LevelSource level, int x, int y, int z) {
        return this.base.getLightColor(level, x, y, z);
    }

    public float getExplosionResistance(Entity source) {
        return this.base.getExplosionResistance(source);
    }

    public int getRenderLayer() {
        return this.base.getRenderLayer();
    }

    public int getResource(int data, Random random) {
        return this.base.getResource(data, random);
    }

    public int getResourceCount(Random random) {
        return this.base.getResourceCount(random);
    }

    /** Stairs are drawn entirely with their base tile's textures and have none of their own. */
    public void registerIcons(IconRegister register) {
    }

    public Icon getTexture(int face, int data) {
        return this.base.getTexture(face, data);
    }

    public Icon getTexture(int face) {
        return this.base.getTexture(face);
    }

    public Icon getTexture(LevelSource level, int x, int y, int z, int face) {
        return this.base.getTexture(level, x, y, z, face);
    }

    public int getTickDelay() {
        return this.base.getTickDelay();
    }

    public AABB getTileAABB(Level level, int x, int y, int z) {
        return this.base.getTileAABB(level, x, y, z);
    }

    public void handleEntityInside(Level level, int x, int y, int z, Entity e, Vec3 current) {
        this.base.handleEntityInside(level, x, y, z, e, current);
    }

    public boolean mayPick() {
        return this.base.mayPick();
    }

    public boolean mayPick(int data, boolean liquid) {
        return this.base.mayPick(data, liquid);
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        return this.base.mayPlace(level, x, y, z);
    }

    public void onPlace(Level level, int x, int y, int z) {
        this.neighborChanged(level, x, y, z, 0);
        this.base.onPlace(level, x, y, z);
    }

    public void onRemove(Level level, int x, int y, int z) {
        this.base.onRemove(level, x, y, z);
    }

    public void spawnResources(Level level, int x, int y, int z, int data, float odds) {
        this.base.spawnResources(level, x, y, z, data, odds);
    }

    public void stepOn(Level level, int x, int y, int z, Entity entity) {
        this.base.stepOn(level, x, y, z, entity);
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        this.base.tick(level, x, y, z, random);
    }

    public boolean use(Level level, int x, int y, int z, Player player) {
        return this.base.use(level, x, y, z, player);
    }

    public void wasExploded(Level level, int x, int y, int z) {
        this.base.wasExploded(level, x, y, z);
    }

    public void setPlacedBy(Level level, int x, int y, int z, Mob by) {
        int dir = Mth.floor(by.yRot * 4.0F / 360.0F + 0.5) & 3;
        if (dir == 0) {
            level.setData(x, y, z, 2);
        }

        if (dir == 1) {
            level.setData(x, y, z, 1);
        }

        if (dir == 2) {
            level.setData(x, y, z, 3);
        }

        if (dir == 3) {
            level.setData(x, y, z, 0);
        }
    }
}
