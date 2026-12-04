package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class EntityEventPacket extends Packet {
    public int entityId;
    public byte eventId;

    public void read(DataInputStream dis) throws IOException {
        this.entityId = dis.readInt();
        this.eventId = dis.readByte();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.entityId);
        dos.writeByte(this.eventId);
    }

    public void handle(PacketListener listener) {
        listener.handleEntityEvent(this);
    }

    public int getEstimatedSize() {
        return 5;
    }
}
