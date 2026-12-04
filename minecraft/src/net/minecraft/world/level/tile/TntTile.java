package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import java.util.Random;
import net.minecraft.world.entity.item.PrimedTnt;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;

public class TntTile extends Tile {
    private Icon iconTop;
    private Icon iconBottom;

    public TntTile(int id) {
        super(id, Material.explosive);
    }

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + "_side");
        this.iconTop = register.registerIcon(this.getTextureName() + "_top");
        this.iconBottom = register.registerIcon(this.getTextureName() + "_bottom");
    }

    public Icon getTexture(int face) {
        if (face == 0) {
            return this.iconBottom;
        } else {
            return face == 1 ? this.iconTop : this.icon;
        }
    }

    public void onPlace(Level level, int x, int y, int z) {
        super.onPlace(level, x, y, z);
        if (level.hasNeighborSignal(x, y, z)) {
            this.destroy(level, x, y, z, 1);
            level.setTile(x, y, z, 0);
        }
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        if (type > 0 && Tile.tiles[type].isSignalSource() && level.hasNeighborSignal(x, y, z)) {
            this.destroy(level, x, y, z, 1);
            level.setTile(x, y, z, 0);
        }
    }

    public int getResourceCount(Random random) {
        return 0;
    }

    public void wasExploded(Level level, int x, int y, int z) {
        PrimedTnt primed = new PrimedTnt(level, x + 0.5F, y + 0.5F, z + 0.5F);
        primed.life = level.random.nextInt(primed.life / 4) + primed.life / 8;
        level.addEntity(primed);
    }

    public void destroy(Level level, int x, int y, int z, int data) {
        if (!level.isOnline) {
            if ((data & 1) == 0) {
                this.popResource(level, x, y, z, new ItemInstance(Tile.tnt.id, 1, 0));
            } else {
                PrimedTnt tnt = new PrimedTnt(level, x + 0.5F, y + 0.5F, z + 0.5F);
                level.addEntity(tnt);
                level.playSound(tnt, "random.fuse", 1.0F, 1.0F);
            }
        }
    }

    public void attack(Level level, int x, int y, int z, Player player) {
        if (player.getSelectedItem() != null && player.getSelectedItem().id == Item.flintAndSteel.id) {
            level.setDataNoUpdate(x, y, z, 1);
        }

        super.attack(level, x, y, z, player);
    }

    public boolean use(Level level, int x, int y, int z, Player player) {
        return super.use(level, x, y, z, player);
    }
}
