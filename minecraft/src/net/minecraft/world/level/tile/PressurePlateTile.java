package net.minecraft.world.level.tile;

import java.util.List;
import java.util.Random;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

public class PressurePlateTile extends Tile {
    private PressurePlateTile.Sensitivity sensitivity;

    protected PressurePlateTile(int id, PressurePlateTile.Sensitivity sensitivity, Material material) {
        super(id, material);
        this.sensitivity = sensitivity;
        this.setTicking(true);
        float o = 0.0625F;
        this.setShape(o, 0.0F, o, 1.0F - o, 0.03125F, 1.0F - o);
    }

    public int getTickDelay() {
        return 20;
    }

    public AABB getAABB(Level level, int x, int y, int z) {
        return null;
    }

    public boolean isSolidRender() {
        return false;
    }

    public boolean isCubeShaped() {
        return false;
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        return level.isSolidTile(x, y - 1, z);
    }

    public void onPlace(Level level, int x, int y, int z) {
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        boolean replace = false;
        if (!level.isSolidTile(x, y - 1, z)) {
            replace = true;
        }

        if (replace) {
            this.spawnResources(level, x, y, z, level.getData(x, y, z));
            level.setTile(x, y, z, 0);
        }
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        if (!level.isOnline) {
            if (level.getData(x, y, z) != 0) {
                this.checkPressed(level, x, y, z);
            }
        }
    }

    public void entityInside(Level level, int x, int y, int z, Entity entity) {
        if (!level.isOnline) {
            if (level.getData(x, y, z) != 1) {
                this.checkPressed(level, x, y, z);
            }
        }
    }

    private void checkPressed(Level level, int x, int y, int z) {
        boolean wasPressed = level.getData(x, y, z) == 1;
        boolean shouldBePressed = false;
        float b = 0.125F;
        List entities = null;
        if (this.sensitivity == PressurePlateTile.Sensitivity.everything) {
            entities = level.getEntities(null, AABB.newTemp(x + b, y, z + b, x + 1 - b, y + 0.25, z + 1 - b));
        }

        if (this.sensitivity == PressurePlateTile.Sensitivity.mobs) {
            entities = level.getEntitiesOfClass(Mob.class, AABB.newTemp(x + b, y, z + b, x + 1 - b, y + 0.25, z + 1 - b));
        }

        if (this.sensitivity == PressurePlateTile.Sensitivity.players) {
            entities = level.getEntitiesOfClass(Player.class, AABB.newTemp(x + b, y, z + b, x + 1 - b, y + 0.25, z + 1 - b));
        }

        if (entities.size() > 0) {
            shouldBePressed = true;
        }

        if (shouldBePressed && !wasPressed) {
            level.setData(x, y, z, 1);
            level.updateNeighborsAt(x, y, z, this.id);
            level.updateNeighborsAt(x, y - 1, z, this.id);
            level.setTilesDirty(x, y, z, x, y, z);
            level.playSound(x + 0.5, y + 0.1, z + 0.5, "random.click", 0.3F, 0.6F);
        }

        if (!shouldBePressed && wasPressed) {
            level.setData(x, y, z, 0);
            level.updateNeighborsAt(x, y, z, this.id);
            level.updateNeighborsAt(x, y - 1, z, this.id);
            level.setTilesDirty(x, y, z, x, y, z);
            level.playSound(x + 0.5, y + 0.1, z + 0.5, "random.click", 0.3F, 0.5F);
        }

        if (shouldBePressed) {
            level.addToTickNextTick(x, y, z, this.id, this.getTickDelay());
        }
    }

    public void onRemove(Level level, int x, int y, int z) {
        int data = level.getData(x, y, z);
        if (data > 0) {
            level.updateNeighborsAt(x, y, z, this.id);
            level.updateNeighborsAt(x, y - 1, z, this.id);
        }

        super.onRemove(level, x, y, z);
    }

    public void updateShape(LevelSource level, int x, int y, int z) {
        boolean pressed = level.getData(x, y, z) == 1;
        float o = 0.0625F;
        if (pressed) {
            this.setShape(o, 0.0F, o, 1.0F - o, 0.03125F, 1.0F - o);
        } else {
            this.setShape(o, 0.0F, o, 1.0F - o, 0.0625F, 1.0F - o);
        }
    }

    public boolean getSignal(LevelSource level, int x, int y, int z, int dir) {
        return level.getData(x, y, z) > 0;
    }

    public boolean getDirectSignal(Level level, int x, int y, int z, int dir) {
        return level.getData(x, y, z) == 0 ? false : dir == 1;
    }

    public boolean isSignalSource() {
        return true;
    }

    public void updateDefaultShape() {
        float x = 0.5F;
        float y = 0.125F;
        float z = 0.5F;
        this.setShape(0.5F - x, 0.5F - y, 0.5F - z, 0.5F + x, 0.5F + y, 0.5F + z);
    }

    public int getPistonReaction() {
        return 1;
    }

    public enum Sensitivity {
        everything,
        mobs,
        players;
    }
}
