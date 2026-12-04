package net.minecraft.world.level;

import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.tile.entity.TileEntity;

public interface LevelListener {
    void tileChanged(int x, int y, int z);

    void setTilesDirty(int x0, int y0, int z0, int x1, int y1, int z1);

    void playSound(String name, double x, double y, double z, float volume, float pitch);

    void addParticle(String name, double x, double y, double z, double xa, double ya, double za);

    void entityAdded(Entity entity);

    void entityRemoved(Entity entity);

    void skyColorChanged();

    void playStreamingMusic(String name, int x, int y, int z);

    void tileEntityChanged(int x, int y, int z, TileEntity te);

    void levelEvent(Player source, int type, int x, int y, int z, int data);
}
