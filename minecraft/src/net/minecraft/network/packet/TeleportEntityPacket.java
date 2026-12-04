package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import net.minecraft.world.entity.Entity;
import util.Mth;

public class TeleportEntityPacket extends Packet {
    public int id;
    public int x;
    public int y;
    public int z;
    public byte yRot;
    public byte xRot;

    public TeleportEntityPacket() {
    }

    public TeleportEntityPacket(Entity e) {
        this.id = e.entityId;
        this.x = Mth.floor(e.x * 32.0);
        this.y = Mth.floor(e.y * 32.0);
        this.z = Mth.floor(e.z * 32.0);
        this.yRot = (byte)(e.yRot * 256.0F / 360.0F);
        this.xRot = (byte)(e.xRot * 256.0F / 360.0F);
    }

    public void read(DataInputStream dis) throws IOException {
        this.id = dis.readInt();
        this.x = dis.readInt();
        this.y = dis.readInt();
        this.z = dis.readInt();
        this.yRot = (byte)dis.read();
        this.xRot = (byte)dis.read();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.id);
        dos.writeInt(this.x);
        dos.writeInt(this.y);
        dos.writeInt(this.z);
        dos.write(this.yRot);
        dos.write(this.xRot);
    }

    public void handle(PacketListener listener) {
        listener.handleTeleportEntity(this);
    }

    public int getEstimatedSize() {
        return 34;
    }
}
