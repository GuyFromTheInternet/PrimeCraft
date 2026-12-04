package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import net.minecraft.world.entity.Entity;

public class SetEntityMotionPacket extends Packet {
    public int id;
    public int xa;
    public int ya;
    public int za;

    public SetEntityMotionPacket() {
    }

    public SetEntityMotionPacket(Entity e) {
        this(e.entityId, e.xd, e.yd, e.zd);
    }

    public SetEntityMotionPacket(int id, double xd, double yd, double zd) {
        this.id = id;
        double m = 3.9;
        if (xd < -m) {
            xd = -m;
        }

        if (yd < -m) {
            yd = -m;
        }

        if (zd < -m) {
            zd = -m;
        }

        if (xd > m) {
            xd = m;
        }

        if (yd > m) {
            yd = m;
        }

        if (zd > m) {
            zd = m;
        }

        this.xa = (int)(xd * 8000.0);
        this.ya = (int)(yd * 8000.0);
        this.za = (int)(zd * 8000.0);
    }

    public void read(DataInputStream dis) throws IOException {
        this.id = dis.readInt();
        this.xa = dis.readShort();
        this.ya = dis.readShort();
        this.za = dis.readShort();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.id);
        dos.writeShort(this.xa);
        dos.writeShort(this.ya);
        dos.writeShort(this.za);
    }

    public void handle(PacketListener listener) {
        listener.handleSetEntityMotion(this);
    }

    public int getEstimatedSize() {
        return 10;
    }
}
