package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.util.HashSet;
import java.util.Set;
import net.minecraft.world.level.TilePos;

public class ExplodePacket extends Packet {
    public double x;
    public double y;
    public double z;
    public float r;
    public Set<TilePos> toBlow;

    public void read(DataInputStream dis) throws IOException {
        this.x = dis.readDouble();
        this.y = dis.readDouble();
        this.z = dis.readDouble();
        this.r = dis.readFloat();
        int count = dis.readInt();
        this.toBlow = new HashSet<>();
        int xp = (int)this.x;
        int yp = (int)this.y;
        int zp = (int)this.z;

        for (int i = 0; i < count; i++) {
            int xx = dis.readByte() + xp;
            int yy = dis.readByte() + yp;
            int zz = dis.readByte() + zp;
            this.toBlow.add(new TilePos(xx, yy, zz));
        }
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeDouble(this.x);
        dos.writeDouble(this.y);
        dos.writeDouble(this.z);
        dos.writeFloat(this.r);
        dos.writeInt(this.toBlow.size());
        int xp = (int)this.x;
        int yp = (int)this.y;
        int zp = (int)this.z;

        for (TilePos tp : this.toBlow) {
            int xx = tp.x - xp;
            int yy = tp.y - yp;
            int zz = tp.z - zp;
            dos.writeByte(xx);
            dos.writeByte(yy);
            dos.writeByte(zz);
        }
    }

    public void handle(PacketListener listener) {
        listener.handleExplosion(this);
    }

    public int getEstimatedSize() {
        return 32 + this.toBlow.size() * 3;
    }
}
