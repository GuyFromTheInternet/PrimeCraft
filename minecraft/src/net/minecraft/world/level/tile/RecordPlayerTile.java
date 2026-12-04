package net.minecraft.world.level.tile;

import net.minecraft.client.renderer.texture.IconRegister;
import net.minecraft.client.renderer.texture.Icon;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemInstance;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.entity.RecordPlayerTileEntity;
import net.minecraft.world.level.tile.entity.TileEntity;

public class RecordPlayerTile extends EntityTile {
    private Icon iconTop;

    protected RecordPlayerTile(int id) {
        super(id, Material.wood);
    }

    public void registerIcons(IconRegister register) {
        this.icon = register.registerIcon(this.getTextureName() + "_side");
        this.iconTop = register.registerIcon(this.getTextureName() + "_top");
    }

    public Icon getTexture(int face) {
        return face == 1 ? this.iconTop : this.icon;
    }

    public boolean use(Level level, int x, int y, int z, Player player) {
        if (level.getData(x, y, z) == 0) {
            return false;
        }

        this.dropRecording(level, x, y, z);
        return true;
    }

    public void setRecording(Level level, int x, int y, int z, int record) {
        if (!level.isOnline) {
            RecordPlayerTileEntity rte = (RecordPlayerTileEntity)level.getTileEntity(x, y, z);
            rte.record = record;
            rte.setChanged();
            level.setData(x, y, z, 1);
        }
    }

    public void dropRecording(Level level, int x, int y, int z) {
        if (!level.isOnline) {
            RecordPlayerTileEntity rte = (RecordPlayerTileEntity)level.getTileEntity(x, y, z);
            int data = rte.record;
            if (data != 0) {
                level.levelEvent(1005, x, y, z, 0);
                level.playStreamingMusic(null, x, y, z);
                rte.record = 0;
                rte.setChanged();
                level.setData(x, y, z, 0);
                int type = data;
                float s = 0.7F;
                double xo = level.random.nextFloat() * s + (1.0F - s) * 0.5;
                double yo = level.random.nextFloat() * s + (1.0F - s) * 0.2 + 0.6;
                double zo = level.random.nextFloat() * s + (1.0F - s) * 0.5;
                ItemEntity item = new ItemEntity(level, x + xo, y + yo, z + zo, new ItemInstance(type, 1, 0));
                item.throwTime = 10;
                level.addEntity(item);
            }
        }
    }

    public void onRemove(Level level, int x, int y, int z) {
        this.dropRecording(level, x, y, z);
        super.onRemove(level, x, y, z);
    }

    public void spawnResources(Level level, int x, int y, int z, int data, float odds) {
        if (!level.isOnline) {
            super.spawnResources(level, x, y, z, data, odds);
        }
    }

    protected TileEntity newTileEntity() {
        return new RecordPlayerTileEntity();
    }
}
