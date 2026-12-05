package net.minecraft.world.entity.item;

import com.mojang.nbt.CompoundTag;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.SandTile;
import util.Mth;

/**
 * A block of sand or gravel falling. It takes over from the block in the same tick the block goes (SandTile), drawn just
 * where the block was and lit as it was (FallingTileRenderer), and when it lands it lies a tick in the place it lands in,
 * drawn just where the block will be, before it becomes that block: the level renderer rebuilds the chunks it leaves and
 * lands in before the next frame, so the block never shows twice, nor not at all.
 */
public class FallingTile extends Entity {
    public int tile;
    public int time = 0;
    /** Ticks it has lain where it landed; -1 while it falls. */
    private int resting = -1;

    public FallingTile(Level level) {
        super(level);
    }

    public FallingTile(Level level, double x, double y, double z, int tile) {
        super(level);
        this.tile = tile;
        this.blocksBuilding = true;
        this.setSize(0.98F, 0.98F);
        this.heightOffset = this.bbHeight / 2.0F;
        this.setPos(x, y, z);
        this.xd = 0.0;
        this.yd = 0.0;
        this.zd = 0.0;
        // Where it was last tick, which it is drawn from until its first tick: where it is, as moveTo would set it.
        this.xOld = this.xo = x;
        this.yOld = this.yo = y;
        this.zOld = this.zo = z;
    }

    protected boolean makeStepSound() {
        return false;
    }

    protected void defineSynchedData() {
    }

    public boolean isPickable() {
        return !this.removed;
    }

    public void tick() {
        if (this.tile == 0) {
            this.remove();
        } else if (this.resting >= 0) {
            this.xo = this.x;
            this.yo = this.y;
            this.zo = this.z;
            int xt = Mth.floor(this.x);
            int yt = Mth.floor(this.y);
            int zt = Mth.floor(this.z);
            if (SandTile.isFree(this.level, xt, yt - 1, zt)) {
                // What it landed on went from under it: it falls on.
                this.resting = -1;
                this.onGround = false;
            } else if (++this.resting >= 2) {
                // It has been drawn at rest for a whole tick: it becomes the block it is drawn as.
                this.remove();
                if ((!this.level.mayPlace(this.tile, xt, yt, zt, true, 1) || !this.level.setTile(xt, yt, zt, this.tile)) && !this.level.isOnline) {
                    this.spawnAtLocation(this.tile, 1);
                }
            }
        } else {
            this.xo = this.x;
            this.yo = this.y;
            this.zo = this.z;
            this.time++;
            this.yd -= 0.04F;
            this.move(this.xd, this.yd, this.zd);
            this.xd *= 0.98F;
            this.yd *= 0.98F;
            this.zd *= 0.98F;
            int xt = Mth.floor(this.x);
            int yt = Mth.floor(this.y);
            int zt = Mth.floor(this.z);
            if (this.level.getTile(xt, yt, zt) == this.tile) {
                this.level.setTile(xt, yt, zt, 0);
            }

            if (this.onGround) {
                // Landed: it comes to rest in the place it lands in, exactly where the block will be (its box, a little
                // smaller than a block, rests on the ground a hundredth lower), and lies there until it is drawn at rest.
                // On something lower than a block (a slab) it stays as it lies, to fall apart into an item.
                this.xd = 0.0;
                this.yd = 0.0;
                this.zd = 0.0;
                if (Math.abs(this.y - (yt + 0.5)) < 0.02) {
                    this.setPos(this.x, yt + 0.5, this.z);
                }

                this.resting = 0;
            } else if (this.time > 100 && !this.level.isOnline) {
                this.spawnAtLocation(this.tile, 1);
                this.remove();
            }
        }
    }

    protected void addAdditonalSaveData(CompoundTag tag) {
        tag.putByte("Tile", (byte)this.tile);
    }

    protected void readAdditionalSaveData(CompoundTag tag) {
        this.tile = tag.getByte("Tile") & 255;
    }

    public Level getLevel() {
        return this.level;
    }
}
