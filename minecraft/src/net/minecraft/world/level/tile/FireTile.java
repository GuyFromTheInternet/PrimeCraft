package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.phys.AABB;

public class FireTile extends Tile {
    private int[] flameOdds = new int[256];
    private int[] burnOdds = new int[256];

    /** Fire is drawn with two differently animated layers, {@code <name>_layer_0} and {@code <name>_layer_1}. */
    private final Icon[] layers = new Icon[2];

    protected FireTile(int id) {
        super(id, Material.fire);
        this.setTicking(true);
    }

    public void registerIcons(IconRegister register) {
        for (int layer = 0; layer < this.layers.length; layer++) {
            this.layers[layer] = register.registerIcon(this.getTextureName() + "_layer_" + layer);
        }

        this.icon = this.layers[0];
    }

    public Icon getLayerIcon(int layer) {
        return this.layers[layer];
    }

    public void init() {
        this.setFlammable(Tile.wood.id, 5, 20);
        this.setFlammable(Tile.fence.id, 5, 20);
        this.setFlammable(Tile.stairs_wood.id, 5, 20);
        this.setFlammable(Tile.treeTrunk.id, 5, 5);
        this.setFlammable(Tile.leaves.id, 30, 60);
        this.setFlammable(Tile.bookshelf.id, 30, 20);
        this.setFlammable(Tile.tnt.id, 15, 100);
        this.setFlammable(Tile.tallgrass.id, 60, 100);
        this.setFlammable(Tile.cloth.id, 30, 60);
    }

    private void setFlammable(int id, int flame, int burn) {
        this.flameOdds[id] = flame;
        this.burnOdds[id] = burn;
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

    public int getRenderShape() {
        return 3;
    }

    public int getResourceCount(Random random) {
        return 0;
    }

    public int getTickDelay() {
        return 40;
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        boolean infiniBurn = level.getTile(x, y - 1, z) == Tile.hellRock.id;
        if (!this.mayPlace(level, x, y, z)) {
            level.setTile(x, y, z, 0);
        }

        if (infiniBurn
            || !level.isRaining()
            || !level.isRainingOn(x, y, z)
                && !level.isRainingOn(x - 1, y, z)
                && !level.isRainingOn(x + 1, y, z)
                && !level.isRainingOn(x, y, z - 1)
                && !level.isRainingOn(x, y, z + 1)) {
            int age = level.getData(x, y, z);
            if (age < 15) {
                level.setDataNoUpdate(x, y, z, age + random.nextInt(3) / 2);
            }

            level.addToTickNextTick(x, y, z, this.id, this.getTickDelay());
            if (!infiniBurn && !this.isValidFireLocation(level, x, y, z)) {
                if (!level.isSolidTile(x, y - 1, z) || age > 3) {
                    level.setTile(x, y, z, 0);
                }
            } else if (!infiniBurn && !this.canBurn(level, x, y - 1, z) && age == 15 && random.nextInt(4) == 0) {
                level.setTile(x, y, z, 0);
            } else {
                this.checkBurn(level, x + 1, y, z, 300, random, age);
                this.checkBurn(level, x - 1, y, z, 300, random, age);
                this.checkBurn(level, x, y - 1, z, 250, random, age);
                this.checkBurn(level, x, y + 1, z, 250, random, age);
                this.checkBurn(level, x, y, z - 1, 300, random, age);
                this.checkBurn(level, x, y, z + 1, 300, random, age);

                for (int xx = x - 1; xx <= x + 1; xx++) {
                    for (int zz = z - 1; zz <= z + 1; zz++) {
                        for (int yy = y - 1; yy <= y + 4; yy++) {
                            if (xx != x || yy != y || zz != z) {
                                int rate = 100;
                                if (yy > y + 1) {
                                    rate += (yy - (y + 1)) * 100;
                                }

                                int odds = this.getFireOdds(level, xx, yy, zz);
                                if (odds > 0) {
                                    int burnOdds = (odds + 40) / (age + 30);
                                    if (burnOdds > 0
                                        && random.nextInt(rate) <= burnOdds
                                        && (!level.isRaining() || !level.isRainingOn(xx, yy, zz))
                                        && !level.isRainingOn(xx - 1, yy, z)
                                        && !level.isRainingOn(xx + 1, yy, zz)
                                        && !level.isRainingOn(xx, yy, zz - 1)
                                        && !level.isRainingOn(xx, yy, zz + 1)) {
                                        int data = age + random.nextInt(5) / 4;
                                        if (data > 15) {
                                            data = 15;
                                        }

                                        level.setTileAndData(xx, yy, zz, this.id, data);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        } else {
            level.setTile(x, y, z, 0);
        }
    }

    private void checkBurn(Level level, int x, int y, int z, int chance, Random random, int age) {
        int odds = this.burnOdds[level.getTile(x, y, z)];
        if (random.nextInt(chance) < odds) {
            boolean wasTnt = level.getTile(x, y, z) == Tile.tnt.id;
            if (random.nextInt(age + 10) < 5 && !level.isRainingOn(x, y, z)) {
                int data = age + random.nextInt(5) / 4;
                if (data > 15) {
                    data = 15;
                }

                level.setTileAndData(x, y, z, this.id, data);
            } else {
                level.setTile(x, y, z, 0);
            }

            if (wasTnt) {
                Tile.tnt.destroy(level, x, y, z, 1);
            }
        }
    }

    private boolean isValidFireLocation(Level level, int x, int y, int z) {
        if (this.canBurn(level, x + 1, y, z)) {
            return true;
        } else if (this.canBurn(level, x - 1, y, z)) {
            return true;
        } else if (this.canBurn(level, x, y - 1, z)) {
            return true;
        } else if (this.canBurn(level, x, y + 1, z)) {
            return true;
        } else {
            return this.canBurn(level, x, y, z - 1) ? true : this.canBurn(level, x, y, z + 1);
        }
    }

    private int getFireOdds(Level level, int x, int y, int z) {
        int odds = 0;
        if (!level.isEmptyTile(x, y, z)) {
            return 0;
        }

        odds = this.getFlammability(level, x + 1, y, z, odds);
        odds = this.getFlammability(level, x - 1, y, z, odds);
        odds = this.getFlammability(level, x, y - 1, z, odds);
        odds = this.getFlammability(level, x, y + 1, z, odds);
        odds = this.getFlammability(level, x, y, z - 1, odds);
        return this.getFlammability(level, x, y, z + 1, odds);
    }

    public boolean mayPick() {
        return false;
    }

    public boolean canBurn(LevelSource level, int x, int y, int z) {
        return this.flameOdds[level.getTile(x, y, z)] > 0;
    }

    public int getFlammability(Level level, int x, int y, int z, int odds) {
        int f = this.flameOdds[level.getTile(x, y, z)];
        return f > odds ? f : odds;
    }

    public boolean mayPlace(Level level, int x, int y, int z) {
        return level.isSolidTile(x, y - 1, z) || this.isValidFireLocation(level, x, y, z);
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        if (!level.isSolidTile(x, y - 1, z) && !this.isValidFireLocation(level, x, y, z)) {
            level.setTile(x, y, z, 0);
        }
    }

    public void onPlace(Level level, int x, int y, int z) {
        if (level.getTile(x, y - 1, z) != Tile.obsidian.id || !Tile.portalTile.trySpawnPortal(level, x, y, z)) {
            if (!level.isSolidTile(x, y - 1, z) && !this.isValidFireLocation(level, x, y, z)) {
                level.setTile(x, y, z, 0);
            } else {
                level.addToTickNextTick(x, y, z, this.id, this.getTickDelay());
            }
        }
    }

    public void animateTick(Level level, int x, int y, int z, Random random) {
        if (random.nextInt(24) == 0) {
            level.playSound(x + 0.5F, y + 0.5F, z + 0.5F, "fire.fire", 1.0F + random.nextFloat(), random.nextFloat() * 0.7F + 0.3F);
        }

        if (!level.isSolidTile(x, y - 1, z) && !Tile.fire.canBurn(level, x, y - 1, z)) {
            if (Tile.fire.canBurn(level, x - 1, y, z)) {
                for (int i = 0; i < 2; i++) {
                    float xx = x + random.nextFloat() * 0.1F;
                    float yy = y + random.nextFloat();
                    float zz = z + random.nextFloat();
                    level.addParticle("largesmoke", xx, yy, zz, 0.0, 0.0, 0.0);
                }
            }

            if (Tile.fire.canBurn(level, x + 1, y, z)) {
                for (int i = 0; i < 2; i++) {
                    float xx = x + 1 - random.nextFloat() * 0.1F;
                    float yy = y + random.nextFloat();
                    float zz = z + random.nextFloat();
                    level.addParticle("largesmoke", xx, yy, zz, 0.0, 0.0, 0.0);
                }
            }

            if (Tile.fire.canBurn(level, x, y, z - 1)) {
                for (int i = 0; i < 2; i++) {
                    float xx = x + random.nextFloat();
                    float yy = y + random.nextFloat();
                    float zz = z + random.nextFloat() * 0.1F;
                    level.addParticle("largesmoke", xx, yy, zz, 0.0, 0.0, 0.0);
                }
            }

            if (Tile.fire.canBurn(level, x, y, z + 1)) {
                for (int i = 0; i < 2; i++) {
                    float xx = x + random.nextFloat();
                    float yy = y + random.nextFloat();
                    float zz = z + 1 - random.nextFloat() * 0.1F;
                    level.addParticle("largesmoke", xx, yy, zz, 0.0, 0.0, 0.0);
                }
            }

            if (Tile.fire.canBurn(level, x, y + 1, z)) {
                for (int i = 0; i < 2; i++) {
                    float xx = x + random.nextFloat();
                    float yy = y + 1 - random.nextFloat() * 0.1F;
                    float zz = z + random.nextFloat();
                    level.addParticle("largesmoke", xx, yy, zz, 0.0, 0.0, 0.0);
                }
            }
        } else {
            for (int i = 0; i < 3; i++) {
                float xx = x + random.nextFloat();
                float yy = y + random.nextFloat() * 0.5F + 0.5F;
                float zz = z + random.nextFloat();
                level.addParticle("largesmoke", xx, yy, zz, 0.0, 0.0, 0.0);
            }
        }
    }
}
