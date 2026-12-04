package net.minecraft.world.level.tile;

import java.util.List;
import java.util.Random;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.item.Minecart;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.phys.AABB;

public class DetectorRailTile extends RailTile {
    public DetectorRailTile(int id) {
        super(id, true);
        this.setTicking(true);
    }

    public int getTickDelay() {
        return 20;
    }

    public boolean isSignalSource() {
        return true;
    }

    public void entityInside(Level level, int x, int y, int z, Entity entity) {
        if (!level.isOnline) {
            int data = level.getData(x, y, z);
            if ((data & 8) == 0) {
                this.checkPressed(level, x, y, z, data);
            }
        }
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        if (!level.isOnline) {
            int data = level.getData(x, y, z);
            if ((data & 8) != 0) {
                this.checkPressed(level, x, y, z, data);
            }
        }
    }

    public boolean getSignal(LevelSource level, int x, int y, int z, int dir) {
        return (level.getData(x, y, z) & 8) != 0;
    }

    public boolean getDirectSignal(Level level, int x, int y, int z, int dir) {
        return (level.getData(x, y, z) & 8) == 0 ? false : dir == 1;
    }

    private void checkPressed(Level level, int x, int y, int z, int data) {
        boolean wasPressed = (data & 8) != 0;
        boolean shouldBePressed = false;
        float b = 0.125F;
        List entities = level.getEntitiesOfClass(Minecart.class, AABB.newTemp(x + b, y, z + b, x + 1 - b, y + 0.25, z + 1 - b));
        if (entities.size() > 0) {
            shouldBePressed = true;
        }

        if (shouldBePressed && !wasPressed) {
            level.setData(x, y, z, data | 8);
            level.updateNeighborsAt(x, y, z, this.id);
            level.updateNeighborsAt(x, y - 1, z, this.id);
            level.setTilesDirty(x, y, z, x, y, z);
        }

        if (!shouldBePressed && wasPressed) {
            level.setData(x, y, z, data & 7);
            level.updateNeighborsAt(x, y, z, this.id);
            level.updateNeighborsAt(x, y - 1, z, this.id);
            level.setTilesDirty(x, y, z, x, y, z);
        }

        if (shouldBePressed) {
            level.addToTickNextTick(x, y, z, this.id, this.getTickDelay());
        }
    }
}
