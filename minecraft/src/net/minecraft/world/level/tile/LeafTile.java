package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.stats.Stats;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.FoliageColor;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.LevelSource;
import net.minecraft.world.level.material.Material;

public class LeafTile extends TransparentTile {
    /** Leaf types by the low two bits of the tile data. */
    public static final String[] TYPE_NAMES = new String[]{"oak", "spruce", "birch"};
    private final Icon[] fancyIcons = new Icon[TYPE_NAMES.length];
    private final Icon[] fastIcons = new Icon[TYPE_NAMES.length];
    int[] checkBuffer;

    protected LeafTile(int id) {
        super(id, Material.leaves, false);
        this.setTicking(true);
    }

    public void registerIcons(IconRegister register) {
        for (int type = 0; type < TYPE_NAMES.length; type++) {
            this.fancyIcons[type] = register.registerIcon(this.getTextureName() + "_" + TYPE_NAMES[type]);
            this.fastIcons[type] = register.registerIcon(this.getTextureName() + "_" + TYPE_NAMES[type] + "_opaque");
        }

        this.icon = this.allowSame ? this.fancyIcons[0] : this.fastIcons[0];
    }

    public int getColor(int data) {
        if ((data & 1) == 1) {
            return FoliageColor.getEvergreenColor();
        } else {
            return (data & 2) == 2 ? FoliageColor.getBirchColor() : FoliageColor.getDefaultColor();
        }
    }

    public int getColor(LevelSource level, int x, int y, int z) {
        int data = level.getData(x, y, z);
        if ((data & 1) == 1) {
            return FoliageColor.getEvergreenColor();
        }

        if ((data & 2) == 2) {
            return FoliageColor.getBirchColor();
        }

        return level.getFoliageColor(x, z);
    }

    /**
     * Now and then lets a leaf fall from the underside of the leaves, where nothing solid lies below them (see
     * FallingLeafParticle): as often as in later versions on a still day, more in the rain's wind, and most in a storm's;
     * a sprig of needles from the spruce more rarely.
     */
    public void animateTick(Level level, int x, int y, int z, Random random) {
        float chance = 0.01F + 0.015F * level.getRainLevel(1.0F) + 0.025F * level.getThunderLevel(1.0F);
        if ((level.getData(x, y, z) & 3) == 1) {
            chance *= 0.3F;
        }

        if (random.nextFloat() < chance && !level.getMaterial(x, y - 1, z).blocksMotion()) {
            level.addParticle("leaf", x + 0.1 + random.nextFloat() * 0.8, y - 0.03, z + 0.1 + random.nextFloat() * 0.8, 0.0, 0.0, 0.0);
        }
    }

    public void onRemove(Level level, int x, int y, int z) {
        byte r = 1;
        int r2 = r + 1;
        if (level.hasChunksAt(x - r2, y - r2, z - r2, x + r2, y + r2, z + r2)) {
            for (int xo = -r; xo <= r; xo++) {
                for (int yo = -r; yo <= r; yo++) {
                    for (int zo = -r; zo <= r; zo++) {
                        int t = level.getTile(x + xo, y + yo, z + zo);
                        if (t == Tile.leaves.id) {
                            int currentData = level.getData(x + xo, y + yo, z + zo);
                            level.setDataNoUpdate(x + xo, y + yo, z + zo, currentData | 8);
                        }
                    }
                }
            }
        }
    }

    public void tick(Level level, int x, int y, int z, Random random) {
        if (!level.isOnline) {
            int currentData = level.getData(x, y, z);
            if ((currentData & 8) != 0) {
                byte r = 4;
                int r2 = r + 1;
                byte W = 32;
                int WW = W * W;
                int WO = W / 2;
                if (this.checkBuffer == null) {
                    this.checkBuffer = new int[W * W * W];
                }

                if (level.hasChunksAt(x - r2, y - r2, z - r2, x + r2, y + r2, z + r2)) {
                    for (int i = -r; i <= r; i++) {
                        for (int j = -r; j <= r; j++) {
                            for (int k = -r; k <= r; k++) {
                                int t = level.getTile(x + i, y + j, z + k);
                                if (t == Tile.treeTrunk.id) {
                                    this.checkBuffer[(i + WO) * WW + (j + WO) * W + k + WO] = 0;
                                } else if (t == Tile.leaves.id) {
                                    this.checkBuffer[(i + WO) * WW + (j + WO) * W + k + WO] = -2;
                                } else {
                                    this.checkBuffer[(i + WO) * WW + (j + WO) * W + k + WO] = -1;
                                }
                            }
                        }
                    }

                    for (int i = 1; i <= 4; i++) {
                        for (int xo = -r; xo <= r; xo++) {
                            for (int yo = -r; yo <= r; yo++) {
                                for (int zo = -r; zo <= r; zo++) {
                                    if (this.checkBuffer[(xo + WO) * WW + (yo + WO) * W + zo + WO] == i - 1) {
                                        if (this.checkBuffer[(xo + WO - 1) * WW + (yo + WO) * W + zo + WO] == -2) {
                                            this.checkBuffer[(xo + WO - 1) * WW + (yo + WO) * W + zo + WO] = i;
                                        }

                                        if (this.checkBuffer[(xo + WO + 1) * WW + (yo + WO) * W + zo + WO] == -2) {
                                            this.checkBuffer[(xo + WO + 1) * WW + (yo + WO) * W + zo + WO] = i;
                                        }

                                        if (this.checkBuffer[(xo + WO) * WW + (yo + WO - 1) * W + zo + WO] == -2) {
                                            this.checkBuffer[(xo + WO) * WW + (yo + WO - 1) * W + zo + WO] = i;
                                        }

                                        if (this.checkBuffer[(xo + WO) * WW + (yo + WO + 1) * W + zo + WO] == -2) {
                                            this.checkBuffer[(xo + WO) * WW + (yo + WO + 1) * W + zo + WO] = i;
                                        }

                                        if (this.checkBuffer[(xo + WO) * WW + (yo + WO) * W + (zo + WO - 1)] == -2) {
                                            this.checkBuffer[(xo + WO) * WW + (yo + WO) * W + (zo + WO - 1)] = i;
                                        }

                                        if (this.checkBuffer[(xo + WO) * WW + (yo + WO) * W + zo + WO + 1] == -2) {
                                            this.checkBuffer[(xo + WO) * WW + (yo + WO) * W + zo + WO + 1] = i;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                int mid = this.checkBuffer[WO * WW + WO * W + WO];
                if (mid >= 0) {
                    level.setDataNoUpdate(x, y, z, currentData & -9);
                } else {
                    this.die(level, x, y, z);
                }
            }
        }
    }

    private void die(Level level, int x, int y, int z) {
        this.spawnResources(level, x, y, z, level.getData(x, y, z));
        level.setTile(x, y, z, 0);
    }

    public int getResourceCount(Random random) {
        return random.nextInt(20) == 0 ? 1 : 0;
    }

    public int getResource(int data, Random random) {
        return Tile.sapling.id;
    }

    public void playerDestroy(Level level, Player player, int x, int y, int z, int data) {
        if (!level.isOnline && player.getSelectedItem() != null && player.getSelectedItem().id == Item.shears.id) {
            player.awardStat(Stats.blockMined[this.id], 1);
            this.popResource(level, x, y, z, new ItemInstance(Tile.leaves.id, 1, data & 3));
        } else {
            super.playerDestroy(level, player, x, y, z, data);
        }
    }

    protected int getSpawnResourcesAuxValue(int data) {
        return data & 3;
    }

    public boolean isSolidRender() {
        return !this.allowSame;
    }

    public Icon getTexture(int face, int data) {
        int type = data & 3;
        if (type >= TYPE_NAMES.length) {
            type = 0;
        }

        return this.allowSame ? this.fancyIcons[type] : this.fastIcons[type];
    }

    public void setFancy(boolean fancyGraphics) {
        this.allowSame = fancyGraphics;
        this.icon = fancyGraphics ? this.fancyIcons[0] : this.fastIcons[0];
    }

    public void stepOn(Level level, int x, int y, int z, Entity entity) {
        super.stepOn(level, x, y, z, entity);
    }
}
