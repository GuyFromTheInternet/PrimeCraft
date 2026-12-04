package net.minecraft.world.item;

import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.RecordPlayerTile;
import net.minecraft.world.level.tile.Tile;

public class RecordingItem extends Item {
    public final String recording;

    protected RecordingItem(int id, String recording) {
        super(id);
        this.recording = recording;
        this.maxStackSize = 1;
    }

    public boolean useOn(ItemInstance instance, Player player, Level level, int x, int y, int z, int face) {
        if (level.getTile(x, y, z) != Tile.recordPlayer.id || level.getData(x, y, z) != 0) {
            return false;
        }

        if (level.isOnline) {
            return true;
        }

        ((RecordPlayerTile)Tile.recordPlayer).setRecording(level, x, y, z, this.id);
        level.levelEvent(null, 1005, x, y, z, this.id);
        instance.count--;
        return true;
    }
}
