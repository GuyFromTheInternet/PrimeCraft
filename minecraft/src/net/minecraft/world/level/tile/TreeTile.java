package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;

public class TreeTile extends Tile {
    /** Log types by tile data. */
    public static final String[] TYPE_NAMES = new String[]{"oak", "spruce", "birch"};
    private final Icon[] iconSides = new Icon[TYPE_NAMES.length];
    private final Icon[] iconTops = new Icon[TYPE_NAMES.length];

    protected TreeTile(int id) {
        super(id, Material.wood);
    }

    public void registerIcons(IconRegister register) {
        for (int type = 0; type < TYPE_NAMES.length; type++) {
            this.iconSides[type] = register.registerIcon(this.getTextureName() + "_" + TYPE_NAMES[type]);
            this.iconTops[type] = register.registerIcon(this.getTextureName() + "_" + TYPE_NAMES[type] + "_top");
        }

        this.icon = this.iconSides[0];
    }

    public int getResourceCount(Random random) {
        return 1;
    }

    public int getResource(int data, Random random) {
        return Tile.treeTrunk.id;
    }

    public void playerDestroy(Level level, Player player, int x, int y, int z, int data) {
        super.playerDestroy(level, player, x, y, z, data);
    }

    public void onRemove(Level level, int x, int y, int z) {
        byte r = 4;
        int r2 = r + 1;
        if (level.hasChunksAt(x - r2, y - r2, z - r2, x + r2, y + r2, z + r2)) {
            for (int xo = -r; xo <= r; xo++) {
                for (int yo = -r; yo <= r; yo++) {
                    for (int zo = -r; zo <= r; zo++) {
                        int t = level.getTile(x + xo, y + yo, z + zo);
                        if (t == Tile.leaves.id) {
                            int currentData = level.getData(x + xo, y + yo, z + zo);
                            if ((currentData & 8) == 0) {
                                level.setDataNoUpdate(x + xo, y + yo, z + zo, currentData | 8);
                            }
                        }
                    }
                }
            }
        }
    }

    public Icon getTexture(int face, int data) {
        int type = data >= 0 && data < TYPE_NAMES.length ? data : 0;
        return face != 0 && face != 1 ? this.iconSides[type] : this.iconTops[type];
    }

    protected int getSpawnResourcesAuxValue(int data) {
        return data;
    }
}
