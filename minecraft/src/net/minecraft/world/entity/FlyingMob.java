package net.minecraft.world.entity;

import net.minecraft.world.level.Level;
import net.minecraft.world.level.tile.Tile;
import util.Mth;

public class FlyingMob extends Mob {
    public FlyingMob(Level level) {
        super(level);
    }

    protected void causeFallDamage(float distance) {
    }

    public void travel(float xa, float ya) {
        if (this.isWasInWater()) {
            this.moveRelative(xa, ya, 0.02F);
            this.move(this.xd, this.yd, this.zd);
            this.xd *= 0.8F;
            this.yd *= 0.8F;
            this.zd *= 0.8F;
        } else if (this.isInLava()) {
            this.moveRelative(xa, ya, 0.02F);
            this.move(this.xd, this.yd, this.zd);
            this.xd *= 0.5;
            this.yd *= 0.5;
            this.zd *= 0.5;
        } else {
            float friction = 0.91F;
            if (this.onGround) {
                friction = 0.54600006F;
                int t = this.level.getTile(Mth.floor(this.x), Mth.floor(this.bb.y0) - 1, Mth.floor(this.z));
                if (t > 0) {
                    friction = Tile.tiles[t].friction * 0.91F;
                }
            }

            float friction2 = 0.16277136F / (friction * friction * friction);
            this.moveRelative(xa, ya, this.onGround ? 0.1F * friction2 : 0.02F);
            friction = 0.91F;
            if (this.onGround) {
                friction = 0.54600006F;
                int tile = this.level.getTile(Mth.floor(this.x), Mth.floor(this.bb.y0) - 1, Mth.floor(this.z));
                if (tile > 0) {
                    friction = Tile.tiles[tile].friction * 0.91F;
                }
            }

            this.move(this.xd, this.yd, this.zd);
            this.xd *= friction;
            this.yd *= friction;
            this.zd *= friction;
        }

        this.walkAnimSpeedO = this.walkAnimSpeed;
        double xxd = this.x - this.xo;
        double zzd = this.z - this.zo;
        float wst = Mth.sqrt(xxd * xxd + zzd * zzd) * 4.0F;
        if (wst > 1.0F) {
            wst = 1.0F;
        }

        this.walkAnimSpeed = this.walkAnimSpeed + (wst - this.walkAnimSpeed) * 0.4F;
        this.walkAnimPos = this.walkAnimPos + this.walkAnimSpeed;
    }

    public boolean onLadder() {
        return false;
    }
}
