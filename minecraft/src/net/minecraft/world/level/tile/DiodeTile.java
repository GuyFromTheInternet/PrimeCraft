package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import util.Mth;

public class DiodeTile extends Tile {
    public static final double[] TORCH_OFFSETS = new double[]{-0.0625, 0.0625, 0.1875, 0.3125};
    private static final int[] DELAY_STEPS = new int[]{1, 2, 3, 4};
    private final boolean on;

    protected DiodeTile(int id, boolean on) {
        super(id, Material.decoration);
        this.on = on;
        this.setShape(0.0F, 0.0F, 0.0F, 1.0F, 0.125F, 1.0F);
    }

    public boolean isCubeShaped() {
        return false;
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        return !level.isSolidTile(x, y - 1, z) ? false : super.mayPlace(level, x, y, z);
    }

    public boolean canSurvive(Level level, int x, int y, int z) {
        return !level.isSolidTile(x, y - 1, z) ? false : super.canSurvive(level, x, y, z);
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        int data = level.getData(x, y, z);
        boolean input = this.hasInput(level, x, y, z, data);
        if (this.on && !input) {
            level.setTileAndData(x, y, z, Tile.diode_off.id, data);
        } else if (!this.on) {
            level.setTileAndData(x, y, z, Tile.diode_on.id, data);
            if (!input) {
                int delay = (data & 12) >> 2;
                level.addToTickNextTick(x, y, z, Tile.diode_on.id, DELAY_STEPS[delay] * 2);
            }
        }
    }

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + (this.on ? "_on" : "_off"));
    }

    /** Face 0 is the texture of the two torches on top, face 1 the top plate; the sides are a stone slab's. */
    public Icon getTexture(int face, int data) {
        if (face == 0) {
            return this.on ? Tile.notGate_on.getTexture(0) : Tile.notGate_off.getTexture(0);
        } else if (face == 1) {
            return this.icon;
        } else {
            return Tile.stoneSlab.getTexture(2);
        }
    }

    public boolean shouldRenderFace(LevelSource level, int x, int y, int z, int face) {
        return face != 0 && face != 1;
    }

    /** Only the torches of a powered repeater glow, not its base. */
    public int getGlow(LevelSource level, int x, int y, int z, int face) {
        return 0;
    }

    public int getRenderShape() {
        return 15;
    }

    public Icon getTexture(int face) {
        return this.getTexture(face, 0);
    }

    public boolean getDirectSignal(Level level, int x, int y, int z, int dir) {
        return this.getSignal(level, x, y, z, dir);
    }

    public boolean getSignal(LevelSource level, int x, int y, int z, int dir) {
        if (!this.on) {
            return false;
        } else {
            int data2 = level.getData(x, y, z) & 3;
            if (data2 == 0 && dir == 3) {
                return true;
            } else if (data2 == 1 && dir == 4) {
                return true;
            } else {
                return data2 == 2 && dir == 2 ? true : data2 == 3 && dir == 5;
            }
        }
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        if (!this.canSurvive(level, x, y, z)) {
            this.spawnResources(level, x, y, z, level.getData(x, y, z));
            level.setTile(x, y, z, 0);
        } else {
            int data = level.getData(x, y, z);
            boolean input = this.hasInput(level, x, y, z, data);
            int delay = (data & 12) >> 2;
            if (this.on && !input) {
                level.addToTickNextTick(x, y, z, this.id, DELAY_STEPS[delay] * 2);
            } else if (!this.on && input) {
                level.addToTickNextTick(x, y, z, this.id, DELAY_STEPS[delay] * 2);
            }
        }
    }

    private boolean hasInput(Level level, int x, int y, int z, int data) {
        int dir = data & 3;
        switch (dir) {
            case 0:
                return level.getSignal(x, y, z + 1, 3) || level.getTile(x, y, z + 1) == Tile.redStoneDust.id && level.getData(x, y, z + 1) > 0;
            case 1:
                return level.getSignal(x - 1, y, z, 4) || level.getTile(x - 1, y, z) == Tile.redStoneDust.id && level.getData(x - 1, y, z) > 0;
            case 2:
                return level.getSignal(x, y, z - 1, 2) || level.getTile(x, y, z - 1) == Tile.redStoneDust.id && level.getData(x, y, z - 1) > 0;
            case 3:
                return level.getSignal(x + 1, y, z, 5) || level.getTile(x + 1, y, z) == Tile.redStoneDust.id && level.getData(x + 1, y, z) > 0;
            default:
                return false;
        }
    }

    public boolean use(Level level, int x, int y, int z, Player player) {
        int data = level.getData(x, y, z);
        int delay = (data & 12) >> 2;
        delay = delay + 1 << 2 & 12;
        level.setData(x, y, z, delay | data & 3);
        return true;
    }

    public boolean isSignalSource() {
        return false;
    }

    public void setPlacedBy(Level level, int x, int y, int z, Mob by) {
        int dir = ((Mth.floor(by.yRot * 4.0F / 360.0F + 0.5) & 3) + 2) % 4;
        level.setData(x, y, z, dir);
        boolean input = this.hasInput(level, x, y, z, dir);
        if (input) {
            level.addToTickNextTick(x, y, z, this.id, 1);
        }
    }

    public void onPlace(Level level, int x, int y, int z) {
        level.updateNeighborsAt(x + 1, y, z, this.id);
        level.updateNeighborsAt(x - 1, y, z, this.id);
        level.updateNeighborsAt(x, y, z + 1, this.id);
        level.updateNeighborsAt(x, y, z - 1, this.id);
        level.updateNeighborsAt(x, y - 1, z, this.id);
        level.updateNeighborsAt(x, y + 1, z, this.id);
    }

    public boolean isSolidRender() {
        return false;
    }

    public int getResource(int data, Random random) {
        return Item.diode.id;
    }

    public void animateTick(Level level, int x, int y, int z, Random random) {
        if (this.on) {
            int data = level.getData(x, y, z);
            double xp = x + 0.5F + (random.nextFloat() - 0.5F) * 0.2;
            double yp = y + 0.4F + (random.nextFloat() - 0.5F) * 0.2;
            double zp = z + 0.5F + (random.nextFloat() - 0.5F) * 0.2;
            double xo = 0.0;
            double zo = 0.0;
            if (random.nextInt(2) == 0) {
                switch (data & 3) {
                    case 0:
                        zo = -0.3125;
                        break;
                    case 1:
                        xo = 0.3125;
                        break;
                    case 2:
                        zo = 0.3125;
                        break;
                    case 3:
                        xo = -0.3125;
                }
            } else {
                int delay = (data & 12) >> 2;
                switch (data & 3) {
                    case 0:
                        zo = TORCH_OFFSETS[delay];
                        break;
                    case 1:
                        xo = -TORCH_OFFSETS[delay];
                        break;
                    case 2:
                        zo = -TORCH_OFFSETS[delay];
                        break;
                    case 3:
                        xo = TORCH_OFFSETS[delay];
                }
            }

            level.addParticle("reddust", xp + xo, yp, zp + zo, 0.0, 0.0, 0.0);
        }
    }
}
