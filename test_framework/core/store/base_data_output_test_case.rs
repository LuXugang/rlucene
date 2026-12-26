/*
 * Licensed to the Apache Software Foundation (ASF) under one or more
 * contributor license agreements.  See the NOTICE file distributed with
 * this work for additional information regarding copyright ownership.
 * The ASF licenses this file to You under the Apache License, Version 2.0
 * (the "License"); you may not use this file except in compliance with
 * the License.  You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */
use rand::Rng;
use rand::RngExt;
use rand_xoshiro::Xoroshiro128Plus;
use rand_xoshiro::rand_core::SeedableRng;

use crate::core::store::DataInput;
use crate::core::store::data_output::DataOutput;
use crate::core::store::output_stream_data_output::OutputStreamDataOutput;
use crate::core::util::close::Closeable;
use crate::core::util::error::lucene_error::Result;
use crate::test_framework::core::util::test_util::TestUtil;

pub trait BaseDataOutputTestCase {
  type DO: DataOutput;

  fn new_instance(&self) -> Result<Self::DO>;
  fn get_bytes(&mut self, instance: Self::DO) -> Vec<u8>;

  fn test_randomized_writes<R>(&mut self, random: &mut R) -> Result<()>
  where
    R: Rng + ?Sized,
  {
    let mut instance = self.new_instance()?;
    let mut buffer = Vec::new();
    let mut os = OutputStreamDataOutput::new(&mut buffer);
    let seed: u64 = random.random();
    let max = 50_000;
    let mut random1 = Xoroshiro128Plus::seed_from_u64(seed);
    let mut random2 = Xoroshiro128Plus::seed_from_u64(seed);

    add_random_data(&mut instance, &mut random1, max)?;
    add_random_data(&mut os, &mut random2, max)?;
    os.close()?;
    drop(os);
    assert_eq!(self.get_bytes(instance), buffer);
    Ok(())
  }
}

#[allow(clippy::enum_variant_names)]
pub enum DataInputAction {
  ReadByte(u8),
  ReadBytes(Vec<u8>),
  ReadBytesRange {
    bytes: Vec<u8>,
    off: usize,
    length: usize,
  },
  ReadInt(i32),
  ReadLong(i64),
  ReadShort(i16),
  ReadVInt(i32),
  ReadZInt(i32),
  ReadZLong(i64),
  ReadVLong(i64),
  ReadString(String),
}

impl DataInputAction {
  pub fn verify<DI>(&self, src: &mut DI) -> Result<()>
  where
    DI: DataInput,
  {
    match self {
      DataInputAction::ReadByte(value) => {
        assert_eq!(src.read_byte()?, *value, "Condition failed for DI");
      },
      DataInputAction::ReadBytes(bytes) => {
        stack_or_heap_buffer!(buffer, u8, bytes.len(), 100, 0);
        src.read_bytes(buffer, 0, bytes.len())?;
        assert_eq!(buffer, bytes.as_slice(), "Condition failed for DI");
      },
      DataInputAction::ReadBytesRange { bytes, off, length } => {
        stack_or_heap_buffer!(read, u8, bytes.len() + *off, 200, 0);
        src.read_bytes(read, *off, *length)?;
        assert_eq!(
          read[*off..*off + *length],
          bytes[*off..*off + *length],
          "read_bytes(&mut [u8], offset)",
        );
      },
      DataInputAction::ReadInt(value) => {
        assert_eq!(src.read_int()?, *value, "readInt()");
      },
      DataInputAction::ReadLong(value) => {
        assert_eq!(src.read_long()?, *value, "readLong()");
      },
      DataInputAction::ReadShort(value) => {
        assert_eq!(src.read_short()?, *value, "readShort()");
      },
      DataInputAction::ReadVInt(value) => {
        assert_eq!(src.read_vint()?, *value, "readVInt()");
      },
      DataInputAction::ReadZInt(value) => {
        assert_eq!(src.read_zint()?, *value, "readZInt()");
      },
      DataInputAction::ReadVLong(value) => {
        assert_eq!(src.read_vlong()?, *value, "readVLong()");
      },
      DataInputAction::ReadZLong(value) => {
        assert_eq!(src.read_zlong()?, *value, "readZLong()");
      },
      DataInputAction::ReadString(value) => {
        assert_eq!(src.read_string()?, value.as_str(), "readString()");
      },
    }
    Ok(())
  }
}

const GENERATOR_COUNT: usize = 11;

pub fn add_random_data<DO, R>(
  dst: &mut DO,
  rnd: &mut R,
  max_add_calls: i32,
) -> Result<Vec<DataInputAction>>
where
  DO: DataOutput,
  R: Rng,
{
  let mut vec: Vec<DataInputAction> = Vec::new();
  let mut chars = Vec::new();
  for _i in 0..max_add_calls {
    let action = match rnd.random_range(0..GENERATOR_COUNT) {
      // 0 `write_byte` / `read_byte`
      0 => {
        let value: u8 = rnd.random();
        dst.write_byte(value)?;
        DataInputAction::ReadByte(value)
      },
      // 1 `write_bytes_with_len` / `read_bytes`.
      1 => {
        let len = rnd.random_range(0..=100);
        let bytes: Vec<u8> = (0..len).map(|_| rnd.random()).collect();
        let bytes_len = bytes.len();
        // Consume two random choices before using the byte-slice APIs to preserve
        // the test randomization sequence.
        let _write_byte_buffer = rnd.random_bool(0.5);
        dst.write_bytes_with_len(&bytes, bytes_len)?;
        let _use_buffers_for_read = rnd.random_bool(0.5);
        DataInputAction::ReadBytes(bytes)
      },
      // 2 `write_bytes_range` / `read_bytes`.
      2 => {
        let len = rnd.random_range(0..=100);
        let bytes: Vec<u8> = (0..len).map(|_| rnd.random()).collect();
        let bytes_len = bytes.len();
        let off = rnd.random_range(0..=bytes_len);
        let length = rnd.random_range(0..=bytes_len - off);
        dst.write_bytes_range(&bytes, off, length)?;
        DataInputAction::ReadBytesRange { bytes, off, length }
      },
      // 3 `write_int` / `read_int`
      3 => {
        let value: i32 = rnd.random();
        dst.write_int(value)?;
        DataInputAction::ReadInt(value)
      },
      // 4 `write_long` / `read_long`
      4 => {
        let value: i64 = rnd.random();
        dst.write_long(value)?;
        DataInputAction::ReadLong(value)
      },
      // 5 `write_short` / `read_short`
      5 => {
        let value: i16 = rnd.random();
        dst.write_short(value)?;
        DataInputAction::ReadShort(value)
      },
      // 6 `write_vint` / `read_vint`
      6 => {
        let value: i32 = rnd.random();
        dst.write_vint(value)?;
        DataInputAction::ReadVInt(value)
      },
      // 7 `write_zint` / `read_zint`
      7 => {
        let value: i32 = rnd.random();
        dst.write_zint(value)?;
        DataInputAction::ReadZInt(value)
      },
      // 8 `write_vlong` / `read_vlong`
      8 => {
        let mut value: i64 = rnd.random();
        value &= (-1i64 as u64 >> 1) as i64;
        dst.write_vlong(value)?;
        DataInputAction::ReadVLong(value)
      },
      // 9 `write_zlong` / `read_zlong`
      9 => {
        let value: i64 = rnd.random();
        dst.write_zlong(value)?;
        DataInputAction::ReadZLong(value)
      },
      // 10 `write_string` / `read_string`
      10 => {
        let length = if rnd.random_range(0..50) == 0 {
          // Occasionally a large blob
          rnd.random_range(2048..=4096)
        } else {
          rnd.random_range(0..=10)
        };
        chars.clear();
        chars.resize(length, 0);
        TestUtil::random_fixed_length_unicode_string(rnd, &mut chars, 0, length);
        let value = String::from_utf16_lossy(&chars);
        dst.write_string(&value)?;
        DataInputAction::ReadString(value)
      },
      _ => unreachable!("Unexpected generator index"),
    };
    vec.push(action);
  }
  Ok(vec)
}
