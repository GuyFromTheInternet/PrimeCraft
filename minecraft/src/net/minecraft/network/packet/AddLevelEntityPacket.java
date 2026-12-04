package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Lightning;
import util.Mth;

public class AddLevelEntityPacket extends Packet {
    public int id;
    public int x;
    public int y;
    public int z;
    public int type;

    public AddLevelEntityPacket() {
    }

    public AddLevelEntityPacket(Entity e) {
        this.id = e.entityId;
        this.x = Mth.floor(e.x * 32.0);
        this.y = Mth.floor(e.y * 32.0);
        this.z = Mth.floor(e.z * 32.0);
        if (e instanceof Lightning) {
            this.type = 1;
        }
    }

    public void read(DataInputStream dis) throws IOException {
        this.id = dis.readInt();
        this.type = dis.readByte();
        this.x = dis.readInt();
        this.y = dis.readInt();
        this.z = dis.readInt();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.id);
        dos.writeByte(this.type);
        dos.writeInt(this.x);
        dos.writeInt(this.y);
        dos.writeInt(this.z);
    }

    public void handle(PacketListener listener) {
        listener.handleAddLevelEntity(this);
    }

    public int getEstimatedSize() {
        return 17;
    }
}
