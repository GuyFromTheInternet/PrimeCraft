package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

public class CakeTile extends Tile {
    private Icon iconSide;
    private Icon iconInner;
    private Icon iconBottom;

    protected CakeTile(int id) {
        super(id, Material.cake);
        this.setTicking(true);
    }

    public void updateShape(LevelSource level, int x, int y, int z) {
        int data = level.getData(x, y, z);
        float r = 0.0625F;
        float xx0 = (1 + data * 2) / 16.0F;
        float h = 0.5F;
        this.setShape(xx0, 0.0F, r, 1.0F - r, h, 1.0F - r);
    }

    public void updateDefaultShape() {
        float r = 0.0625F;
        float y1 = 0.5F;
        this.setShape(r, 0.0F, r, 1.0F - r, y1, 1.0F - r);
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        int data = level.getData(x, y, z);
        float r = 0.0625F;
        float xx0 = (1 + data * 2) / 16.0F;
        float h = 0.5F;
        return AABB.newTemp(x + xx0, y, z + r, x + 1 - r, y + h - r, z + 1 - r);
    }

    public AABB getTileAABB(Level level, int x, int y, int z) {
        int data = level.getData(x, y, z);
        float r = 0.0625F;
        float xx0 = (1 + data * 2) / 16.0F;
        float h = 0.5F;
        return AABB.newTemp(x + xx0, y, z + r, x + 1 - r, y + h, z + 1 - r);
    }

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + "_top");
        this.iconSide = register.registerIcon(this.getTextureName() + "_side");
        this.iconInner = register.registerIcon(this.getTextureName() + "_inner");
        this.iconBottom = register.registerIcon(this.getTextureName() + "_bottom");
    }

    public Icon getTexture(int face, int data) {
        if (face == 1) {
            return this.icon;
        } else if (face == 0) {
            return this.iconBottom;
        } else {
            return data > 0 && face == 4 ? this.iconInner : this.iconSide;
        }
    }

    public Icon getTexture(int face) {
        if (face == 1) {
            return this.icon;
        } else {
            return face == 0 ? this.iconBottom : this.iconSide;
        }
    }

    public boolean isCubeShaped() {
        return false;
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean use(Level level, int x, int y, int z, Player player) {
        this.eat(level, x, y, z, player);
        return true;
    }

    public void attack(Level level, int x, int y, int z, Player player) {
        this.eat(level, x, y, z, player);
    }

    private void eat(Level level, int x, int y, int z, Player player) {
        if (player.health < 20) {
            player.heal(3);
            int age = level.getData(x, y, z) + 1;
            if (age >= 6) {
                level.setTile(x, y, z, 0);
            } else {
                level.setData(x, y, z, age);
                level.setTileDirty(x, y, z);
            }
        }
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        return !super.mayPlace(level, x, y, z) ? false : this.canSurvive(level, x, y, z);
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        if (!this.canSurvive(level, x, y, z)) {
            this.spawnResources(level, x, y, z, level.getData(x, y, z));
            level.setTile(x, y, z, 0);
        }
    }

    public boolean canSurvive(Level level, int x, int y, int z) {
        return level.getMaterial(x, y - 1, z).isSolid();
    }

    public int getResourceCount(Random random) {
        return 0;
    }

    public int getResource(int data, Random random) {
        return 0;
    }
}
