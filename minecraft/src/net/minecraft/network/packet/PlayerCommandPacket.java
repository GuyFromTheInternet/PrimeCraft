package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import net.minecraft.world.entity.Entity;

public class PlayerCommandPacket extends Packet {
    public int id;
    public int action;

    public PlayerCommandPacket() {
    }

    public PlayerCommandPacket(Entity e, int action) {
        this.id = e.entityId;
        this.action = action;
    }

    public void read(DataInputStream dis) throws IOException {
        this.id = dis.readInt();
        this.action = dis.readByte();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.id);
        dos.writeByte(this.action);
    }

    public void handle(PacketListener listener) {
        listener.handlePlayerCommand(this);
    }

    public int getEstimatedSize() {
        return 5;
    }
}
