package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class RemoveEntityPacket extends Packet {
    public int id;

    public void read(DataInputStream dis) throws IOException {
        this.id = dis.readInt();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.id);
    }

    public void handle(PacketListener listener) {
        listener.handleRemoveEntity(this);
    }

    public int getEstimatedSize() {
        return 4;
    }
}
