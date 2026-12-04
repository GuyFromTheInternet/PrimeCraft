package net.minecraft.world.level.tile;

import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.material.Material;
import net.minecraft.world.level.tile.entity.MusicTileEntity;
import net.minecraft.world.level.tile.entity.TileEntity;

public class MusicTile extends EntityTile {
    public MusicTile(int id) {
        super(id, Material.wood);
    }

    public void neighborChanged(Level level, int x, int y, int z, int type) {
        if (type > 0 && Tile.tiles[type].isSignalSource()) {
            boolean signal = level.hasDirectSignal(x, y, z);
            MusicTileEntity mte = (MusicTileEntity)level.getTileEntity(x, y, z);
            if (mte.on != signal) {
                if (signal) {
                    mte.playNote(level, x, y, z);
                }

                mte.on = signal;
            }
        }
    }

    public boolean use(Level level, int x, int y, int z, Player player) {
        if (level.isOnline) {
            return true;
        }

        MusicTileEntity mte = (MusicTileEntity)level.getTileEntity(x, y, z);
        mte.tune();
        mte.playNote(level, x, y, z);
        return true;
    }

    public void attack(Level level, int x, int y, int z, Player player) {
        if (!level.isOnline) {
            MusicTileEntity mte = (MusicTileEntity)level.getTileEntity(x, y, z);
            mte.playNote(level, x, y, z);
        }
    }

    protected TileEntity newTileEntity() {
        return new MusicTileEntity();
    }

    public void triggerEvent(Level level, int x, int y, int z, int b0, int b1) {
        float pitch = (float)Math.pow(2.0, (b1 - 12) / 12.0);
        String ss = "harp";
        if (b0 == 1) {
            ss = "bd";
        }

        if (b0 == 2) {
            ss = "snare";
        }

        if (b0 == 3) {
            ss = "hat";
        }

        if (b0 == 4) {
            ss = "bassattack";
        }

        level.playSound(x + 0.5, y + 0.5, z + 0.5, "note." + ss, 3.0F, pitch);
        level.addParticle("note", x + 0.5, y + 1.2, z + 0.5, b1 / 24.0, 0.0, 0.0);
    }
}
